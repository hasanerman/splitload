use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use splitload_bridge::{Request, Response};

const MAX_MESSAGE: usize = 1 << 20;
const START_WAIT: Duration = Duration::from_secs(10);

#[cfg(windows)]
const APP_EXE: &str = "splitload-desktop.exe";
#[cfg(not(windows))]
const APP_EXE: &str = "splitload-desktop";

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let resp = match read_native() {
        Ok(Some(raw)) => match serde_json::from_slice::<Request>(&raw) {
            Ok(req) => deliver(req).await,
            Err(e) => Response::err(format!("bad message: {e}")),
        },
        Ok(None) => return,
        Err(e) => Response::err(format!("read failed: {e}")),
    };
    let _ = write_native(&resp);
}

async fn deliver(req: Request) -> Response {
    if let Ok(resp) = splitload_bridge::send(&req).await {
        return resp;
    }
    if req == Request::Ping {
        return Response::err("app not running");
    }
    if let Err(e) = launch_app() {
        return Response::err(format!("could not start app: {e}"));
    }
    let deadline = tokio::time::Instant::now() + START_WAIT;
    while tokio::time::Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(250)).await;
        if let Ok(resp) = splitload_bridge::send(&req).await {
            return resp;
        }
    }
    Response::err("app did not start in time")
}

fn app_path() -> io::Result<PathBuf> {
    let exe = std::env::current_exe()?;
    let dir = exe.parent().ok_or(io::ErrorKind::NotFound)?;
    Ok(dir.join(APP_EXE))
}

#[cfg(windows)]
fn launch_app() -> io::Result<()> {
    use std::os::windows::process::CommandExt;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
    let path = app_path()?;
    // chrome host u job objecte koyuyo, host kapaninca uygulama da olmesin diye job dan kac
    let base = DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP;
    Command::new(&path)
        .creation_flags(base | CREATE_BREAKAWAY_FROM_JOB)
        .spawn()
        .or_else(|_| Command::new(&path).creation_flags(base).spawn())
        .map(drop)
}

#[cfg(not(windows))]
fn launch_app() -> io::Result<()> {
    Command::new(app_path()?).spawn().map(drop)
}

fn read_native() -> io::Result<Option<Vec<u8>>> {
    let mut stdin = io::stdin().lock();
    let mut len = [0u8; 4];
    match stdin.read_exact(&mut len) {
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        other => other?,
    }
    let n = u32::from_le_bytes(len) as usize;
    if n > MAX_MESSAGE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "message too large",
        ));
    }
    let mut buf = vec![0u8; n];
    stdin.read_exact(&mut buf)?;
    Ok(Some(buf))
}

fn write_native(resp: &Response) -> io::Result<()> {
    let bytes = serde_json::to_vec(resp).map_err(io::Error::other)?;
    let mut out = io::stdout().lock();
    out.write_all(&(bytes.len() as u32).to_le_bytes())?;
    out.write_all(&bytes)?;
    out.flush()
}
