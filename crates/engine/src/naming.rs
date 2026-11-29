use std::path::{Path, PathBuf};

const RESERVED: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

pub fn from_content_disposition(value: &str) -> Option<String> {
    let mut plain = None;
    for part in value.split(';').map(str::trim) {
        let Some((key, val)) = part.split_once('=') else {
            continue;
        };
        match key.trim().to_ascii_lowercase().as_str() {
            "filename*" => {
                let val = val.trim().trim_matches('"');
                let encoded = val.splitn(3, '\'').nth(2).unwrap_or(val);
                return Some(percent_decode(encoded));
            }
            "filename" => plain = Some(val.trim().trim_matches('"').to_string()),
            _ => {}
        }
    }
    plain.filter(|s| !s.is_empty())
}

pub fn from_url(url: &reqwest::Url) -> Option<String> {
    let last = url.path_segments()?.rev().find(|s| !s.is_empty())?;
    Some(percent_decode(last)).filter(|s| !s.is_empty())
}

pub fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok();
            if let Some(b) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn sanitize(name: &str) -> String {
    let mut clean: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();

    // windows sondaki nokta ve boslugu sesizce siliyo, sonra dosya bulunamıyo
    while clean.ends_with(['.', ' ']) {
        clean.pop();
    }
    let clean = clean.trim_start().to_string();
    let mut clean = if clean.is_empty() {
        "download".to_string()
    } else {
        clean
    };

    let stem = clean.split('.').next().unwrap_or("").to_ascii_uppercase();
    if RESERVED.contains(&stem.as_str()) {
        clean.insert(0, '_');
    }

    if clean.len() > 180 {
        let (stem, ext) = split_ext(&clean);
        let mut cut = 180usize.saturating_sub(ext.len()).min(stem.len());
        while !stem.is_char_boundary(cut) {
            cut -= 1;
        }
        clean = format!("{}{}", &stem[..cut], ext);
    }
    clean
}

fn split_ext(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(i) if i > 0 && name.len() - i <= 10 => (&name[..i], &name[i..]),
        _ => (name, ""),
    }
}

pub fn unique_path(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    let (stem, ext) = split_ext(name);
    (1..)
        .map(|n| dir.join(format!("{stem} ({n}){ext}")))
        .find(|p| !p.exists())
        .expect("infinite iterator")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disposition_prefers_utf8() {
        let v =
            r#"attachment; filename="fallback.zip"; filename*=UTF-8''r%C3%BCya%20dosyas%C4%B1.zip"#;
        assert_eq!(from_content_disposition(v).unwrap(), "rüya dosyası.zip");
    }

    #[test]
    fn disposition_plain() {
        assert_eq!(
            from_content_disposition(r#"attachment; filename="a b.iso""#).unwrap(),
            "a b.iso"
        );
    }

    #[test]
    fn sanitize_windows_traps() {
        assert_eq!(sanitize("con.txt"), "_con.txt");
        assert_eq!(sanitize("a:b?.exe. "), "a_b_.exe");
        assert_eq!(sanitize("   "), "download");
    }

    #[test]
    fn url_name() {
        let u = reqwest::Url::parse("https://x.com/files/my%20file.tar.gz?sig=1").unwrap();
        assert_eq!(from_url(&u).unwrap(), "my file.tar.gz");
    }
}
