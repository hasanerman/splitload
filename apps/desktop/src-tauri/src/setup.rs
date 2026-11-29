use std::path::PathBuf;
use std::process::Command;

use serde::Serialize;
use tauri::{AppHandle, Manager};
use tauri_plugin_opener::OpenerExt;

struct Known {
    id: &'static str,
    name: &'static str,
    page: &'static str,
    #[cfg_attr(not(windows), allow(dead_code))]
    paths: &'static [&'static str],
    #[cfg_attr(any(windows, target_os = "macos"), allow(dead_code))]
    bins: &'static [&'static str],
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    app: &'static str,
}

const KNOWN: &[Known] = &[
    Known {
        id: "chrome",
        name: "Google Chrome",
        page: "chrome://extensions",
        paths: &[
            r"%ProgramFiles%\Google\Chrome\Application\chrome.exe",
            r"%ProgramFiles(x86)%\Google\Chrome\Application\chrome.exe",
            r"%LOCALAPPDATA%\Google\Chrome\Application\chrome.exe",
        ],
        bins: &["google-chrome", "google-chrome-stable"],
        app: "Google Chrome.app/Contents/MacOS/Google Chrome",
    },
    Known {
        id: "edge",
        name: "Microsoft Edge",
        page: "edge://extensions",
        paths: &[
            r"%ProgramFiles(x86)%\Microsoft\Edge\Application\msedge.exe",
            r"%ProgramFiles%\Microsoft\Edge\Application\msedge.exe",
        ],
        bins: &["microsoft-edge", "microsoft-edge-stable"],
        app: "Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
    },
    Known {
        id: "brave",
        name: "Brave",
        page: "chrome://extensions",
        paths: &[
            r"%ProgramFiles%\BraveSoftware\Brave-Browser\Application\brave.exe",
            r"%LOCALAPPDATA%\BraveSoftware\Brave-Browser\Application\brave.exe",
        ],
        bins: &["brave-browser", "brave"],
        app: "Brave Browser.app/Contents/MacOS/Brave Browser",
    },
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub installed: bool,
}

#[cfg(windows)]
fn expand(raw: &str) -> Option<PathBuf> {
    let mut out = String::new();
    let mut rest = raw;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let end = after.find('%')?;
        out.push_str(&std::env::var(&after[..end]).ok()?);
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    Some(PathBuf::from(out))
}

fn locate(k: &Known) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        k.paths
            .iter()
            .filter_map(|p| expand(p))
            .find(|p| p.exists())
    }
    #[cfg(target_os = "macos")]
    {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        [
            Some(PathBuf::from("/Applications")),
            home.map(|h| h.join("Applications")),
        ]
        .into_iter()
        .flatten()
        .map(|d| d.join(k.app))
        .find(|p| p.exists())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let path = std::env::var_os("PATH")?;
        k.bins.iter().find_map(|b| {
            std::env::split_paths(&path)
                .map(|d| d.join(b))
                .find(|p| p.exists())
        })
    }
}

pub fn browsers() -> Vec<BrowserInfo> {
    KNOWN
        .iter()
        .map(|k| BrowserInfo {
            id: k.id,
            name: k.name,
            installed: locate(k).is_some(),
        })
        .collect()
}

pub fn extension_dir(app: &AppHandle) -> Option<PathBuf> {
    let bundled = app.path().resource_dir().ok().map(|d| d.join("extension"));
    // dev modunda resource yok, repodaki klasore bak
    let dev = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../extension"));
    [bundled, Some(dev)]
        .into_iter()
        .flatten()
        .find(|d| d.join("manifest.json").exists())
        .and_then(|d| d.canonicalize().ok())
        .map(clean)
}

fn clean(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy();
    match s.strip_prefix(r"\\?\") {
        Some(short) => PathBuf::from(short),
        None => p,
    }
}

#[derive(Serialize)]
pub struct SetupInfo {
    pub folder: String,
    pub page: String,
}

pub fn open_setup(app: &AppHandle, id: &str) -> Result<SetupInfo, String> {
    let known = KNOWN.iter().find(|k| k.id == id).ok_or("unknown browser")?;
    let exe = locate(known).ok_or("browser not installed")?;
    let dir = extension_dir(app).ok_or("extension folder missing")?;
    // tarayici zaten aciksa yeni pencere acmazsa sayfa arkada kaliyo
    Command::new(exe)
        .arg("--new-window")
        .arg(known.page)
        .spawn()
        .map_err(|e| e.to_string())?;
    app.opener()
        .reveal_item_in_dir(dir.join("manifest.json"))
        .map_err(|e| e.to_string())?;
    Ok(SetupInfo {
        folder: dir.to_string_lossy().into_owned(),
        page: if known.id == "brave" {
            "brave://extensions".into()
        } else {
            known.page.into()
        },
    })
}
