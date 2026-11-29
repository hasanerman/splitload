use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use splitload_bridge::{HOST_NAME, Request, Response};

use crate::downloads::Downloads;

pub const EXTENSION_ID: &str = "midancigphgaoikfgcceibbijajfiahc";

#[cfg(windows)]
const HOST_EXE: &str = "splitload-host.exe";
#[cfg(not(windows))]
const HOST_EXE: &str = "splitload-host";

#[derive(Default)]
pub struct Link {
    listening: AtomicBool,
    last_seen: AtomicU64,
    problem: Mutex<Option<String>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkStatus {
    pub listening: bool,
    pub registered: bool,
    pub problem: Option<String>,
    pub extension_id: &'static str,
    pub extension_seen: Option<u64>,
}

impl Link {
    pub fn status(&self) -> LinkStatus {
        let problem = self.problem.lock().unwrap().clone();
        LinkStatus {
            listening: self.listening.load(Ordering::SeqCst),
            registered: problem.is_none(),
            problem,
            extension_id: EXTENSION_ID,
            extension_seen: match self.last_seen.load(Ordering::SeqCst) {
                0 => None,
                t => Some(t),
            },
        }
    }

    fn seen(&self) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        self.last_seen.store(now, Ordering::SeqCst);
    }

    fn fail(&self, msg: String) {
        *self.problem.lock().unwrap() = Some(msg);
    }
}

pub fn start(dl: Arc<Downloads>, link: Arc<Link>, data_dir: &Path) {
    if let Err(e) = register(data_dir) {
        link.fail(e);
    }
    tauri::async_runtime::spawn(async move {
        link.listening.store(true, Ordering::SeqCst);
        let seen = link.clone();
        let handler = move |req: Request| {
            let dl = dl.clone();
            seen.seen();
            async move {
                match req {
                    Request::Ping => Response::ok(0),
                    Request::Add {
                        urls,
                        referrer,
                        cookies,
                        user_agent,
                    } => match dl.add_from_browser(urls, referrer, cookies, user_agent) {
                        Ok(n) => Response::ok(n),
                        Err(e) => Response::err(e),
                    },
                }
            }
        };
        if let Err(e) = splitload_bridge::serve(handler).await {
            link.listening.store(false, Ordering::SeqCst);
            link.fail(format!("bridge: {e}"));
        }
    });
}

fn register(data_dir: &Path) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let host = exe.parent().ok_or("no exe dir")?.join(HOST_EXE);
    if !host.exists() {
        return Err(format!("host binary missing: {}", host.display()));
    }
    let manifest = serde_json::json!({
        "name": HOST_NAME,
        "description": "Splitload download manager",
        "path": host,
        "type": "stdio",
        "allowed_origins": [format!("chrome-extension://{EXTENSION_ID}/")],
    });
    let body = serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?;
    let dir = data_dir.join("native-host");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = dir.join(format!("{HOST_NAME}.json"));
    std::fs::write(&file, &body).map_err(|e| e.to_string())?;
    platform::install(&file, &body)
}

#[cfg(windows)]
mod platform {
    use super::*;
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    const BROWSERS: &[&str] = &[
        r"Software\Google\Chrome\NativeMessagingHosts",
        r"Software\Microsoft\Edge\NativeMessagingHosts",
        r"Software\Chromium\NativeMessagingHosts",
        r"Software\BraveSoftware\Brave-Browser\NativeMessagingHosts",
    ];

    pub fn install(manifest: &Path, _body: &[u8]) -> Result<(), String> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let value = manifest.to_string_lossy().into_owned();
        for base in BROWSERS {
            let (key, _) = hkcu
                .create_subkey(format!(r"{base}\{HOST_NAME}"))
                .map_err(|e| e.to_string())?;
            key.set_value("", &value).map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod platform {
    use super::*;
    use std::path::PathBuf;

    fn targets() -> Vec<PathBuf> {
        let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
            return Vec::new();
        };
        #[cfg(target_os = "macos")]
        let roots = [
            "Library/Application Support/Google/Chrome",
            "Library/Application Support/Microsoft Edge",
            "Library/Application Support/Chromium",
            "Library/Application Support/BraveSoftware/Brave-Browser",
        ];
        #[cfg(not(target_os = "macos"))]
        let roots = [
            ".config/google-chrome",
            ".config/microsoft-edge",
            ".config/chromium",
            ".config/BraveSoftware/Brave-Browser",
        ];
        roots
            .iter()
            .map(|r| home.join(r))
            .filter(|p| p.exists())
            .map(|p| p.join("NativeMessagingHosts"))
            .collect()
    }

    pub fn install(_manifest: &Path, body: &[u8]) -> Result<(), String> {
        for dir in targets() {
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            std::fs::write(dir.join(format!("{HOST_NAME}.json")), body)
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}
