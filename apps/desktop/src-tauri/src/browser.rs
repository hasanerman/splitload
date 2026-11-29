use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use splitload_bridge::{HOST_NAME, Request, Response};

use crate::downloads::Downloads;

pub const EXTENSION_ID: &str = "midancigphgaoikfgcceibbijajfiahc";
pub const FIREFOX_ID: &str = "splitload@splitload.app";
// magazalar kendi id sini veriyo, yayinlaninca buraya yaz
const CHROME_STORE_ID: Option<&str> = None;
const EDGE_STORE_ID: Option<&str> = None;
#[cfg_attr(not(windows), allow(dead_code))]
const CHROME_UPDATE_URL: &str = "https://clients2.google.com/service/update2/crx";
#[cfg_attr(not(windows), allow(dead_code))]
const EDGE_UPDATE_URL: &str = "https://edge.microsoft.com/extensionwebstorebase/v1/crx";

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
    let bundled = exe.parent().ok_or("no exe dir")?.join(HOST_EXE);
    if !bundled.exists() {
        return Err(format!("host binary missing: {}", bundled.display()));
    }
    let dir = data_dir.join("native-host");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let host = stable_host(&bundled, &dir)?;
    let origins: Vec<String> = std::iter::once(EXTENSION_ID)
        .chain(CHROME_STORE_ID)
        .chain(EDGE_STORE_ID)
        .map(|id| format!("chrome-extension://{id}/"))
        .collect();
    let chromium = serde_json::json!({
        "name": HOST_NAME,
        "description": "Splitload download manager",
        "path": host,
        "type": "stdio",
        "allowed_origins": origins,
    });
    let firefox = serde_json::json!({
        "name": HOST_NAME,
        "description": "Splitload download manager",
        "path": host,
        "type": "stdio",
        "allowed_extensions": [FIREFOX_ID],
    });
    let chromium = write_manifest(&dir.join(format!("{HOST_NAME}.json")), &chromium)?;
    let firefox = write_manifest(&dir.join(format!("{HOST_NAME}.firefox.json")), &firefox)?;
    platform::install(&chromium, &firefox)?;
    platform::offer_store_extensions();
    Ok(())
}

#[cfg(windows)]
fn stable_host(bundled: &Path, _dir: &Path) -> Result<std::path::PathBuf, String> {
    Ok(bundled.to_path_buf())
}

// appimage her acilista baska yere mount ediliyo, tarayici sabit bi yol istiyo
#[cfg(not(windows))]
fn stable_host(bundled: &Path, dir: &Path) -> Result<std::path::PathBuf, String> {
    use std::os::unix::fs::PermissionsExt;
    let target = dir.join(HOST_EXE);
    let tmp = dir.join(format!("{HOST_EXE}.tmp"));
    std::fs::copy(bundled, &tmp).map_err(|e| e.to_string())?;
    std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755))
        .map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &target).map_err(|e| e.to_string())?;
    Ok(target)
}

struct Manifest {
    #[cfg_attr(not(windows), allow(dead_code))]
    path: std::path::PathBuf,
    #[cfg_attr(windows, allow(dead_code))]
    body: Vec<u8>,
}

fn write_manifest(path: &Path, value: &serde_json::Value) -> Result<Manifest, String> {
    let body = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
    std::fs::write(path, &body).map_err(|e| e.to_string())?;
    Ok(Manifest {
        path: path.to_path_buf(),
        body,
    })
}

#[cfg(windows)]
mod platform {
    use super::*;
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    const CHROMIUM: &[&str] = &[
        r"Software\Google\Chrome\NativeMessagingHosts",
        r"Software\Microsoft\Edge\NativeMessagingHosts",
        r"Software\Chromium\NativeMessagingHosts",
        r"Software\BraveSoftware\Brave-Browser\NativeMessagingHosts",
    ];
    const FIREFOX: &str = r"Software\Mozilla\NativeMessagingHosts";

    fn point(base: &str, manifest: &Path) -> Result<(), String> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let (key, _) = hkcu
            .create_subkey(format!(r"{base}\{HOST_NAME}"))
            .map_err(|e| e.to_string())?;
        key.set_value("", &manifest.to_string_lossy().into_owned())
            .map_err(|e| e.to_string())
    }

    pub fn install(chromium: &Manifest, firefox: &Manifest) -> Result<(), String> {
        for base in CHROMIUM {
            point(base, &chromium.path)?;
        }
        point(FIREFOX, &firefox.path)
    }

    // magazadan yayinlaninca tarayici eklentiyi kendisi onersin diye, id yoksa hic dokunma
    pub fn offer_store_extensions() {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let offers = [
            (
                r"Software\Google\Chrome\Extensions",
                CHROME_STORE_ID,
                CHROME_UPDATE_URL,
            ),
            (
                r"Software\Microsoft\Edge\Extensions",
                EDGE_STORE_ID,
                EDGE_UPDATE_URL,
            ),
        ];
        for (base, id, url) in offers {
            let Some(id) = id else { continue };
            if let Ok((key, _)) = hkcu.create_subkey(format!(r"{base}\{id}")) {
                let _ = key.set_value("update_url", &url);
            }
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use super::*;
    use std::path::PathBuf;

    fn targets(roots: &[&str], leaf: &str) -> Vec<PathBuf> {
        let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
            return Vec::new();
        };
        roots
            .iter()
            .map(|r| home.join(r))
            .filter(|p| p.exists())
            .map(|p| p.join(leaf))
            .collect()
    }

    #[cfg(target_os = "macos")]
    const CHROMIUM: &[&str] = &[
        "Library/Application Support/Google/Chrome",
        "Library/Application Support/Microsoft Edge",
        "Library/Application Support/Chromium",
        "Library/Application Support/BraveSoftware/Brave-Browser",
    ];
    #[cfg(not(target_os = "macos"))]
    const CHROMIUM: &[&str] = &[
        ".config/google-chrome",
        ".config/microsoft-edge",
        ".config/chromium",
        ".config/BraveSoftware/Brave-Browser",
    ];
    #[cfg(target_os = "macos")]
    const FIREFOX: &[&str] = &["Library/Application Support/Mozilla"];
    #[cfg(not(target_os = "macos"))]
    const FIREFOX: &[&str] = &[".mozilla"];

    fn place(dirs: Vec<PathBuf>, body: &[u8]) -> Result<(), String> {
        for dir in dirs {
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            std::fs::write(dir.join(format!("{HOST_NAME}.json")), body)
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn install(chromium: &Manifest, firefox: &Manifest) -> Result<(), String> {
        place(targets(CHROMIUM, "NativeMessagingHosts"), &chromium.body)?;
        #[cfg(target_os = "macos")]
        let leaf = "NativeMessagingHosts";
        #[cfg(not(target_os = "macos"))]
        let leaf = "native-messaging-hosts";
        place(targets(FIREFOX, leaf), &firefox.body)
    }

    pub fn offer_store_extensions() {}
}
