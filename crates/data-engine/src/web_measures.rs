//! Web & external data Measures: Weather (Open-Meteo JSON), RSS/Atom feeds,
//! JSON dot-path extraction, and capability-gated HTTP/1.1 GET poller.

use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;
use thiserror::Error;

/// Maximum response body size accepted from web measures (1 MiB).
pub const MAX_HTTP_BODY_BYTES: usize = 1024 * 1024;

/// Errors returned by web measure fetch/parse operations.
#[derive(Debug, Error)]
pub enum WebMeasureError {
    /// Invalid URL format.
    #[error("invalid URL: {0}")]
    InvalidUrl(String),
    /// Domain not permitted by package/user capability allowlist.
    #[error("HTTP GET blocked: domain '{0}' is not in capability allowlist")]
    DomainDenied(String),
    /// Network or I/O error.
    #[error("network I/O error: {0}")]
    Io(#[from] std::io::Error),
    /// Response exceeded allowed size limit.
    #[error("response body exceeded {MAX_HTTP_BODY_BYTES} byte limit")]
    BodyTooLarge,
}

/// Normalized weather snapshot parsed from Open-Meteo JSON.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WeatherSnapshot {
    /// Temperature in Celsius.
    pub temp_c: f64,
    /// Temperature in Fahrenheit.
    pub temp_f: f64,
    /// Relative humidity percentage.
    pub humidity_percent: Option<f64>,
    /// Wind speed in km/h.
    pub wind_kmh: Option<f64>,
    /// Human-readable WMO weather description.
    pub condition: String,
}

/// Single headline extracted from an RSS or Atom XML feed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeedItem {
    /// Item title.
    pub title: String,
    /// Item link URL.
    pub link: String,
}

/// Parses an Open-Meteo `/v1/forecast?current=...` JSON response.
#[must_use]
pub fn parse_open_meteo_json(json: &str) -> Option<WeatherSnapshot> {
    let val: serde_json::Value = serde_json::from_str(json).ok()?;
    let current = val.get("current").or_else(|| val.get("current_weather"))?;
    let temp_c = current
        .get("temperature_2m")
        .or_else(|| current.get("temperature"))
        .and_then(serde_json::Value::as_f64)?;
    let humidity_percent = current
        .get("relative_humidity_2m")
        .and_then(serde_json::Value::as_f64);
    let wind_kmh = current
        .get("wind_speed_10m")
        .or_else(|| current.get("windspeed"))
        .and_then(serde_json::Value::as_f64);
    let code = current
        .get("weather_code")
        .or_else(|| current.get("weathercode"))
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0);
    Some(WeatherSnapshot {
        temp_c,
        temp_f: temp_c * 9.0 / 5.0 + 32.0,
        humidity_percent,
        wind_kmh,
        condition: wmo_condition(code).to_string(),
    })
}

/// Maps a WMO weather code into a concise label.
#[must_use]
pub const fn wmo_condition(code: u64) -> &'static str {
    match code {
        0 => "Clear",
        1..=3 => "Partly Cloudy",
        45 | 48 => "Fog",
        51..=57 => "Drizzle",
        61..=67 => "Rain",
        71..=77 => "Snow",
        80..=82 => "Showers",
        95..=99 => "Thunderstorm",
        _ => "Cloudy",
    }
}

/// Extracts a field from a JSON document using a dot-separated path (e.g., `data.rates.USD`).
#[must_use]
pub fn extract_json_field(json: &str, dot_path: &str) -> Option<String> {
    let mut current: serde_json::Value = serde_json::from_str(json).ok()?;
    for seg in dot_path.split('.').filter(|s| !s.is_empty()) {
        if let Ok(idx) = seg.parse::<usize>() {
            current = current.get(idx)?.clone();
        } else {
            current = current.get(seg)?.clone();
        }
    }
    match current {
        serde_json::Value::String(s) => Some(s),
        serde_json::Value::Null => None,
        other => Some(other.to_string()),
    }
}

/// Extracts `<item>` (RSS) or `<entry>` (Atom) headlines without heavy XML dependencies.
#[must_use]
pub fn parse_feed_items(xml: &str, limit: usize) -> Vec<FeedItem> {
    let mut out = Vec::new();
    for block in split_xml_blocks(xml, "item")
        .into_iter()
        .chain(split_xml_blocks(xml, "entry"))
    {
        if out.len() >= limit {
            break;
        }
        let title = extract_xml_tag(block, "title")
            .map(unescape_xml)
            .unwrap_or_default();
        if title.is_empty() {
            continue;
        }
        let link = extract_xml_tag(block, "link")
            .or_else(|| extract_atom_href(block))
            .map(unescape_xml)
            .unwrap_or_default();
        out.push(FeedItem { title, link });
    }
    out
}

fn split_xml_blocks<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut blocks = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find(&open) {
        let after_open = &rest[start..];
        let Some(end_tag_pos) = after_open.find('>') else {
            break;
        };
        let body_start = end_tag_pos + 1;
        let Some(close_pos) = after_open[body_start..].find(&close) else {
            break;
        };
        blocks.push(&after_open[body_start..body_start + close_pos]);
        rest = &after_open[body_start + close_pos + close.len()..];
    }
    blocks
}

fn extract_xml_tag<'a>(block: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = block.find(&open)? + open.len();
    let end = block[start..].find(&close)? + start;
    let raw = block[start..end].trim();
    let raw = raw
        .strip_prefix("<![CDATA[")
        .and_then(|s| s.strip_suffix("]]>"))
        .unwrap_or(raw);
    Some(raw.trim())
}

fn extract_atom_href(block: &str) -> Option<&str> {
    let pos = block.find("<link")?;
    let sub = &block[pos..];
    let href_pos = sub.find("href=\"")? + 6;
    let end = sub[href_pos..].find('"')? + href_pos;
    Some(&sub[href_pos..end])
}

fn unescape_xml(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
}

/// Capability-gated HTTP/1.1 GET client with domain allowlist, timeout, and size cap.
pub fn http_get_scoped(
    url: &str,
    allowed_domains: &[String],
    timeout: Duration,
) -> Result<String, WebMeasureError> {
    let rest = url.strip_prefix("http://").ok_or_else(|| {
        WebMeasureError::InvalidUrl(
            "only http:// supported by built-in lightweight client".to_string(),
        )
    })?;
    let (authority, path) = match rest.split_once('/') {
        Some((a, p)) => (a, format!("/{p}")),
        None => (rest, "/".to_string()),
    };
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) => (
            h,
            p.parse::<u16>()
                .map_err(|_| WebMeasureError::InvalidUrl(url.to_string()))?,
        ),
        None => (authority, 80),
    };

    let host_lower = host.to_ascii_lowercase();
    let allowed = allowed_domains.iter().any(|d| {
        let dl = d.trim().to_ascii_lowercase();
        host_lower == dl || host_lower.ends_with(&format!(".{dl}"))
    });
    if !allowed {
        return Err(WebMeasureError::DomainDenied(host.to_string()));
    }

    let addr = (host, port)
        .to_socket_addrs()?
        .next()
        .ok_or_else(|| WebMeasureError::InvalidUrl(format!("could not resolve host '{host}'")))?;
    let mut stream = TcpStream::connect_timeout(&addr, timeout)?;
    stream.set_read_timeout(Some(timeout))?;
    stream.set_write_timeout(Some(timeout))?;

    let req = format!(
        "GET {path} HTTP/1.1\r\nHost: {authority}\r\nUser-Agent: Parget/0.1\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(req.as_bytes())?;
    stream.flush()?;

    let mut raw = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        let n = stream.read(&mut chunk)?;
        if n == 0 {
            break;
        }
        if raw.len() + n > MAX_HTTP_BODY_BYTES + 16_384 {
            return Err(WebMeasureError::BodyTooLarge);
        }
        raw.extend_from_slice(&chunk[..n]);
    }
    let text = String::from_utf8_lossy(&raw);
    let body = text
        .split_once("\r\n\r\n")
        .map_or(text.as_ref(), |(_, b)| b);
    Ok(body.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::thread;

    #[test]
    fn parses_weather_json_fields_and_rss() {
        let w_json = r#"{"current":{"temperature_2m":24.5,"relative_humidity_2m":52,"wind_speed_10m":11.2,"weather_code":1}}"#;
        let w = parse_open_meteo_json(w_json).expect("weather");
        assert!((w.temp_c - 24.5).abs() < 0.01);
        assert_eq!(w.condition, "Partly Cloudy");

        assert_eq!(
            extract_json_field(w_json, "current.temperature_2m").as_deref(),
            Some("24.5")
        );

        let rss = r#"<rss><channel><item><title><![CDATA[Parget &amp; Rust]]></title><link>https://example.com</link></item></channel></rss>"#;
        let items = parse_feed_items(rss, 5);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "Parget & Rust");
    }

    #[test]
    fn http_get_scoped_enforces_allowlist_and_fetches_loopback() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = listener.local_addr().expect("addr").port();
        thread::spawn(move || {
            if let Ok((mut s, _)) = listener.accept() {
                let mut buf = [0u8; 512];
                let _ = s.read(&mut buf);
                let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello");
            }
        });

        let url = format!("http://127.0.0.1:{port}/test");
        assert!(
            http_get_scoped(&url, &["other.local".to_string()], Duration::from_secs(2)).is_err()
        );
        let body = http_get_scoped(&url, &["127.0.0.1".to_string()], Duration::from_secs(2))
            .expect("fetch");
        assert_eq!(body, "hello");
    }
}
