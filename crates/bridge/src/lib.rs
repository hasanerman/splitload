use std::future::Future;
use std::io;
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};

pub const HOST_NAME: &str = "app.splitload.host";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const MAX_MESSAGE: u64 = 1 << 20;
const REPLY_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Request {
    Ping,
    #[serde(rename_all = "camelCase")]
    Add {
        urls: Vec<String>,
        #[serde(default)]
        referrer: Option<String>,
        #[serde(default)]
        cookies: Option<String>,
        #[serde(default)]
        user_agent: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Response {
    pub ok: bool,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub added: usize,
    pub version: String,
}

impl Response {
    pub fn ok(added: usize) -> Self {
        Self {
            ok: true,
            error: None,
            added,
            version: VERSION.into(),
        }
    }

    pub fn err(msg: impl Into<String>) -> Self {
        Self {
            ok: false,
            error: Some(msg.into()),
            added: 0,
            version: VERSION.into(),
        }
    }
}

pub fn endpoint() -> String {
    if let Ok(custom) = std::env::var("SPLITLOAD_BRIDGE_ENDPOINT") {
        return custom;
    }
    let user: String = std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_else(|_| "user".into())
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();
    platform::name_for(&user)
}

pub async fn send(req: &Request) -> io::Result<Response> {
    send_to(&endpoint(), req).await
}

pub async fn send_to(name: &str, req: &Request) -> io::Result<Response> {
    let stream = platform::connect(name).await?;
    let (r, mut w) = tokio::io::split(stream);
    write_line(&mut w, req).await?;
    tokio::time::timeout(REPLY_TIMEOUT, read_line(r))
        .await
        .map_err(|_| io::Error::from(io::ErrorKind::TimedOut))?
}

pub async fn serve<F, Fut>(handler: F) -> io::Result<()>
where
    F: Fn(Request) -> Fut + Clone + Send + Sync + 'static,
    Fut: Future<Output = Response> + Send + 'static,
{
    serve_at(&endpoint(), handler).await
}

pub async fn serve_at<F, Fut>(name: &str, handler: F) -> io::Result<()>
where
    F: Fn(Request) -> Fut + Clone + Send + Sync + 'static,
    Fut: Future<Output = Response> + Send + 'static,
{
    platform::serve(name, handler).await
}

async fn answer<S, F, Fut>(stream: S, handler: F) -> io::Result<()>
where
    S: AsyncRead + AsyncWrite + Unpin,
    F: Fn(Request) -> Fut,
    Fut: Future<Output = Response>,
{
    let (r, mut w) = tokio::io::split(stream);
    let resp = match read_line::<Request, _>(r).await {
        Ok(req) => handler(req).await,
        Err(e) => Response::err(format!("bad request: {e}")),
    };
    write_line(&mut w, &resp).await
}

async fn read_line<T: DeserializeOwned, R: AsyncRead + Unpin>(r: R) -> io::Result<T> {
    let mut line = String::new();
    BufReader::new(r.take(MAX_MESSAGE))
        .read_line(&mut line)
        .await?;
    serde_json::from_str(&line).map_err(io::Error::other)
}

async fn write_line<T: Serialize, W: AsyncWrite + Unpin>(w: &mut W, msg: &T) -> io::Result<()> {
    let mut bytes = serde_json::to_vec(msg).map_err(io::Error::other)?;
    bytes.push(b'\n');
    w.write_all(&bytes).await?;
    w.flush().await
}

#[cfg(windows)]
mod platform {
    use std::future::Future;
    use std::io;
    use std::time::Duration;

    use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeClient, ServerOptions};

    use super::{Request, Response};

    const ERROR_PIPE_BUSY: i32 = 231;

    pub fn name_for(user: &str) -> String {
        format!(r"\\.\pipe\splitload-bridge-{user}")
    }

    pub async fn connect(name: &str) -> io::Result<NamedPipeClient> {
        for _ in 0..40 {
            match ClientOptions::new().open(name) {
                Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY) => {
                    tokio::time::sleep(Duration::from_millis(25)).await;
                }
                other => return other,
            }
        }
        Err(io::ErrorKind::TimedOut.into())
    }

    pub async fn serve<F, Fut>(name: &str, handler: F) -> io::Result<()>
    where
        F: Fn(Request) -> Fut + Clone + Send + Sync + 'static,
        Fut: Future<Output = Response> + Send + 'static,
    {
        // first_pipe_instance: ikinci bi uygulama acılırsa ayni pipe i calamasin
        let mut server = ServerOptions::new()
            .first_pipe_instance(true)
            .reject_remote_clients(true)
            .create(name)?;
        loop {
            server.connect().await?;
            let conn = server;
            server = ServerOptions::new()
                .reject_remote_clients(true)
                .create(name)?;
            let h = handler.clone();
            tokio::spawn(async move {
                let _ = super::answer(conn, h).await;
            });
        }
    }
}

#[cfg(unix)]
mod platform {
    use std::future::Future;
    use std::io;
    use std::os::unix::fs::PermissionsExt;

    use tokio::net::{UnixListener, UnixStream};

    use super::{Request, Response};

    pub fn name_for(user: &str) -> String {
        let dir = std::env::var("XDG_RUNTIME_DIR")
            .unwrap_or_else(|_| std::env::temp_dir().to_string_lossy().into_owned());
        format!("{dir}/splitload-bridge-{user}.sock")
    }

    pub async fn connect(name: &str) -> io::Result<UnixStream> {
        UnixStream::connect(name).await
    }

    pub async fn serve<F, Fut>(name: &str, handler: F) -> io::Result<()>
    where
        F: Fn(Request) -> Fut + Clone + Send + Sync + 'static,
        Fut: Future<Output = Response> + Send + 'static,
    {
        if UnixStream::connect(name).await.is_ok() {
            return Err(io::ErrorKind::AddrInUse.into());
        }
        let _ = std::fs::remove_file(name);
        let listener = UnixListener::bind(name)?;
        std::fs::set_permissions(name, std::fs::Permissions::from_mode(0o600))?;
        loop {
            let (stream, _) = listener.accept().await?;
            let h = handler.clone();
            tokio::spawn(async move {
                let _ = super::answer(stream, h).await;
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unique() -> String {
        platform::name_for(&format!("test{}", std::process::id()))
    }

    #[tokio::test]
    async fn roundtrip_add() {
        let name = unique();
        let server_name = name.clone();
        tokio::spawn(async move {
            serve_at(&server_name, |req| async move {
                match req {
                    Request::Add { urls, .. } => Response::ok(urls.len()),
                    Request::Ping => Response::ok(0),
                }
            })
            .await
        });
        tokio::time::sleep(Duration::from_millis(100)).await;

        let req = Request::Add {
            urls: vec!["https://a.test/x".into(), "https://a.test/y".into()],
            referrer: None,
            cookies: Some("s=1".into()),
            user_agent: None,
        };
        let first = send_to(&name, &req).await.unwrap();
        let second = send_to(&name, &Request::Ping).await.unwrap();
        assert_eq!(first, Response::ok(2));
        assert_eq!(second, Response::ok(0));
    }

    #[tokio::test]
    async fn second_server_is_refused() {
        let name = unique() + "b";
        let n2 = name.clone();
        tokio::spawn(async move { serve_at(&n2, |_| async { Response::ok(0) }).await });
        tokio::time::sleep(Duration::from_millis(100)).await;
        let again = serve_at(&name, |_| async { Response::ok(0) }).await;
        assert!(again.is_err());
    }

    #[test]
    fn wire_format_is_camel_case() {
        let raw = r#"{"type":"add","urls":["https://a.test/x"],"userAgent":"ua"}"#;
        let req: Request = serde_json::from_str(raw).unwrap();
        assert_eq!(
            req,
            Request::Add {
                urls: vec!["https://a.test/x".into()],
                referrer: None,
                cookies: None,
                user_agent: Some("ua".into()),
            }
        );
    }
}
