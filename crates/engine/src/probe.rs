use std::time::Duration;

use reqwest::header::{self, HeaderMap, HeaderValue};
use reqwest::{Client, Response, StatusCode, Url};

use crate::error::{EngineError, Result};
use crate::naming;

#[derive(Debug, Clone)]
pub struct RemoteInfo {
    pub size: Option<u64>,
    pub ranged: bool,
    pub validator: Option<String>,
    pub filename: Option<String>,
}

pub async fn probe(client: &Client, url: &Url, headers: &HeaderMap) -> Result<RemoteInfo> {
    // head yerine 0-0 range get, bircok cdn head e yalan soyluyo
    let resp = client
        .get(url.clone())
        .headers(headers.clone())
        .header(header::RANGE, "bytes=0-0")
        .header(header::ACCEPT_ENCODING, "identity")
        .send()
        .await?;
    let resp = check_status(resp)?;

    let status = resp.status();
    let h = resp.headers();
    let (size, ranged) = if status == StatusCode::PARTIAL_CONTENT {
        let total = h
            .get(header::CONTENT_RANGE)
            .and_then(|v| v.to_str().ok())
            .and_then(parse_content_range)
            .and_then(|(_, _, total)| total);
        (total, total.is_some())
    } else {
        (content_length(h), false)
    };

    let filename = h
        .get(header::CONTENT_DISPOSITION)
        .and_then(|v| v.to_str().ok())
        .and_then(naming::from_content_disposition)
        .or_else(|| naming::from_url(resp.url()))
        .or_else(|| naming::from_url(url));

    Ok(RemoteInfo {
        size,
        ranged,
        validator: validator(h),
        filename,
    })
}

pub fn check_status(resp: Response) -> Result<Response> {
    let status = resp.status();
    if status.is_success() {
        return Ok(resp);
    }
    let retry_after = resp
        .headers()
        .get(header::RETRY_AFTER)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse::<u64>().ok())
        .map(Duration::from_secs);
    Err(EngineError::Status {
        status: status.as_u16(),
        retry_after,
    })
}

pub fn validator(h: &HeaderMap) -> Option<String> {
    let etag = h.get(header::ETAG).and_then(|v| v.to_str().ok());
    match etag {
        Some(e) if !e.starts_with("W/") => Some(e.to_string()),
        _ => h
            .get(header::LAST_MODIFIED)
            .and_then(|v| v.to_str().ok())
            .map(String::from),
    }
}

pub fn if_range(validator: &str) -> Option<HeaderValue> {
    HeaderValue::from_str(validator).ok()
}

fn content_length(h: &HeaderMap) -> Option<u64> {
    h.get(header::CONTENT_LENGTH)?.to_str().ok()?.parse().ok()
}

pub fn parse_content_range(v: &str) -> Option<(u64, u64, Option<u64>)> {
    let rest = v.trim().strip_prefix("bytes")?.trim_start();
    let (range, total) = rest.split_once('/')?;
    let (a, b) = range.split_once('-')?;
    let total = match total.trim() {
        "*" => None,
        t => Some(t.parse().ok()?),
    };
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?, total))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_range_forms() {
        assert_eq!(
            parse_content_range("bytes 0-0/1234"),
            Some((0, 0, Some(1234)))
        );
        assert_eq!(parse_content_range("bytes 10-99/*"), Some((10, 99, None)));
        assert_eq!(parse_content_range("items 1-2/3"), None);
    }
}
