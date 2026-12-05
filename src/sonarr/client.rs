use crate::error::{Error, Result};
use crate::js::{normalize, stringify};
use crate::jsonparse;
use crate::sonarr::format::{redact_urls, REDACTED};
use reqwest::{Method, StatusCode};
use serde_json::{json, Value};
use std::time::Duration;

#[derive(Clone)]
pub struct SonarrClient {
    pub base_url: String,
    pub api_key: String,
    pub timeout_ms: u64,
    http: reqwest::Client,
}

struct Raw {
    status: u16,
    content_type: String,
    text: String,
}

fn fetch_failed() -> Error {
    Error::named("TypeError", "fetch failed")
}

impl SonarrClient {
    pub fn new(base_url: &str, api_key: &str) -> Self {
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .expect("http client");
        Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            api_key: api_key.to_string(),
            timeout_ms: 30000,
            http,
        }
    }

    pub fn with_timeout_ms(mut self, ms: u64) -> Self {
        self.timeout_ms = ms;
        self
    }

    async fn request(&self, method: Method, path: &str, body: Option<&Value>) -> Result<Raw> {
        let url = format!("{}{}", self.base_url, path);
        let mut parsed = reqwest::Url::parse(&url)
            .map_err(|_| Error::named("TypeError", format!("Failed to parse URL from {url}")))?;
        if parsed.query() == Some("") {
            parsed.set_query(None);
        }
        let mut req = self
            .http
            .request(method, parsed)
            .timeout(Duration::from_millis(self.timeout_ms))
            .header("X-Api-Key", &self.api_key)
            .header("Accept", "application/json");
        if let Some(b) = body {
            req = req
                .header("Content-Type", "application/json")
                .body(stringify(b));
        }
        let res = req.send().await.map_err(|e| {
            if e.is_timeout() {
                Error::new(format!(
                    "Sonarr request timed out after {}ms",
                    self.timeout_ms
                ))
            } else {
                fetch_failed()
            }
        })?;
        let status = res.status();
        if matches!(status.as_u16(), 301 | 302 | 303 | 307 | 308) {
            return Err(fetch_failed());
        }
        let ct = res
            .headers()
            .get_all("content-type")
            .iter()
            .map(|v| String::from_utf8_lossy(v.as_bytes()).into_owned())
            .collect::<Vec<_>>()
            .join(", ");
        let reason = reason_phrase(&res, status);
        let bytes = res.bytes().await.map_err(|e| {
            if e.is_timeout() {
                Error::new(format!(
                    "Sonarr request timed out after {}ms",
                    self.timeout_ms
                ))
            } else {
                Error::named("TypeError", "terminated")
            }
        })?;
        let text = decode(&bytes);
        if !status.is_success() {
            let body = redact_urls(&text.replace(&self.api_key, REDACTED));
            return Err(Error::new(format!(
                "{} {}: {}",
                status.as_u16(),
                reason,
                body
            )));
        }
        Ok(Raw {
            status: status.as_u16(),
            content_type: ct,
            text,
        })
    }

    async fn fetch(&self, method: Method, path: &str, body: Option<&Value>) -> Result<Value> {
        let raw = self.request(method, path, body).await?;
        if raw.status == 204 {
            return Ok(json!({"success": true}));
        }
        if !raw.content_type.contains("application/json") {
            return Ok(Value::String(raw.text));
        }
        if raw.text.is_empty() {
            return Ok(json!({"success": true}));
        }
        jsonparse::parse(&raw.text)
            .map(|v| normalize(&v))
            .map_err(|m| Error::named("SyntaxError", m))
    }

    pub async fn fetch_text(&self, path: &str) -> Result<String> {
        Ok(self.request(Method::GET, path, None).await?.text)
    }

    pub async fn get(&self, path: &str) -> Result<Value> {
        self.fetch(Method::GET, path, None).await
    }

    pub async fn post(&self, path: &str, body: Option<&Value>) -> Result<Value> {
        self.fetch(Method::POST, path, body).await
    }

    pub async fn put(&self, path: &str, body: Option<&Value>) -> Result<Value> {
        self.fetch(Method::PUT, path, body).await
    }

    pub async fn delete(&self, path: &str, body: Option<&Value>) -> Result<Value> {
        self.fetch(Method::DELETE, path, body).await
    }
}

fn reason_phrase(res: &reqwest::Response, status: StatusCode) -> String {
    match res.extensions().get::<hyper::ext::ReasonPhrase>() {
        Some(custom) => String::from_utf8_lossy(custom.as_bytes()).into_owned(),
        None => status.canonical_reason().unwrap_or("").to_string(),
    }
}

fn decode(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    text.strip_prefix('\u{feff}').unwrap_or(&text).to_string()
}

pub fn normalize_base_url(url: &str) -> String {
    let lower = url.to_ascii_lowercase();
    let with_scheme = if lower.starts_with("http://") || lower.starts_with("https://") {
        url.to_string()
    } else {
        format!("http://{url}")
    };
    with_scheme.trim_end_matches('/').to_string()
}
