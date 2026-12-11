use std::time::Duration;

use reqwest::header::{
    HeaderMap, HeaderValue, ACCEPT, CACHE_CONTROL, CONTENT_TYPE, ETAG, IF_MODIFIED_SINCE, IF_NONE_MATCH,
    LAST_MODIFIED,
};
use reqwest::{Client, StatusCode, Url};
use serde::{Deserialize, Serialize};

use super::{CatalogError, MAX_CATALOG_BYTES};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(12);
const MAX_VALIDATOR_BYTES: usize = 512;

#[derive(Default, Deserialize, Serialize)]
pub(super) struct Validators {
    etag: Option<String>,
    last_modified: Option<String>,
}

impl Validators {
    pub(super) fn from_headers(headers: &HeaderMap) -> Self {
        let value = |name| {
            headers
                .get(name)
                .and_then(|header| header.to_str().ok())
                .filter(|value| !value.is_empty() && value.len() <= MAX_VALIDATOR_BYTES)
                .map(String::from)
        };
        Self {
            etag: value(ETAG),
            last_modified: value(LAST_MODIFIED),
        }
    }

    pub(super) fn sanitize(&mut self) {
        for field in [&mut self.etag, &mut self.last_modified] {
            if field.as_ref().is_some_and(|value| {
                value.is_empty() || value.len() > MAX_VALIDATOR_BYTES || HeaderValue::from_str(value).is_err()
            }) {
                *field = None;
            }
        }
    }

    pub(super) fn with_previous(self, previous: Self) -> Self {
        Self {
            etag: self.etag.or(previous.etag),
            last_modified: self.last_modified.or(previous.last_modified),
        }
    }
}

pub(super) enum CachePolicy {
    Store(Validators),
    NoStore,
}

impl CachePolicy {
    fn from_headers(headers: &HeaderMap) -> Self {
        if headers.get_all(CACHE_CONTROL).iter().any(has_no_store) {
            Self::NoStore
        } else {
            Self::Store(Validators::from_headers(headers))
        }
    }

    pub(super) fn with_previous(self, previous: Validators) -> Self {
        match self {
            Self::Store(validators) => Self::Store(validators.with_previous(previous)),
            Self::NoStore => Self::NoStore,
        }
    }
}

fn has_no_store(header: &HeaderValue) -> bool {
    // Split directives at unquoted commas.
    let mut quoted = false;
    let mut escaped = false;
    header
        .as_bytes()
        .split(|&byte| {
            if escaped {
                escaped = false;
                return false;
            }
            match byte {
                b'\\' if quoted => escaped = true,
                b'"' => quoted = !quoted,
                _ => {}
            }
            byte == b',' && !quoted
        })
        .any(|directive| directive.trim_ascii().eq_ignore_ascii_case(b"no-store"))
}

pub(super) enum RemoteCatalog {
    Modified { bytes: Vec<u8>, cache: CachePolicy },
    NotModified(CachePolicy),
}

pub(super) fn client() -> Result<Client, CatalogError> {
    Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(REQUEST_TIMEOUT)
        .user_agent(concat!("quranify/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(request_error)
}

pub(super) async fn fetch(
    client: &Client,
    url: &Url,
    validators: Option<&Validators>,
) -> Result<RemoteCatalog, CatalogError> {
    let mut request = client
        .get(url.clone())
        .timeout(REQUEST_TIMEOUT)
        .header(ACCEPT, "application/json");
    let mut conditional = false;
    if let Some(validators) = validators {
        if let Some(etag) = &validators.etag {
            request = request.header(IF_NONE_MATCH, etag);
            conditional = true;
        }
        if let Some(last_modified) = &validators.last_modified {
            request = request.header(IF_MODIFIED_SINCE, last_modified);
            conditional = true;
        }
    }
    let mut response = request.send().await.map_err(request_error)?;
    let status = response.status();
    if status == StatusCode::NOT_MODIFIED && conditional {
        return Ok(RemoteCatalog::NotModified(CachePolicy::from_headers(
            response.headers(),
        )));
    }
    if status.is_server_error()
        || status == StatusCode::REQUEST_TIMEOUT
        || status == StatusCode::TOO_MANY_REQUESTS
    {
        return Err(CatalogError::Unavailable(format!(
            "The catalog server returned HTTP {}.",
            status.as_u16()
        )));
    }
    if status != StatusCode::OK {
        return Err(CatalogError::Rejected(status));
    }
    let content_type = response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|header| header.to_str().ok())
        .and_then(|header| header.split(';').next())
        .map(|media_type| media_type.trim().to_ascii_lowercase());
    if !content_type.as_deref().is_some_and(|media_type| {
        media_type == "application/json"
            || (media_type.starts_with("application/") && media_type.ends_with("+json"))
            || (media_type == "text/plain" && url.path().ends_with(".json"))
    }) {
        return Err(CatalogError::InvalidCatalog(
            "The catalog URL must serve JSON or a plain-text .json file.".into(),
        ));
    }
    if response
        .content_length()
        .is_some_and(|size| size > MAX_CATALOG_BYTES as u64)
    {
        return Err(size_limit_error());
    }

    let cache = CachePolicy::from_headers(response.headers());
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(request_error)? {
        if bytes.len() + chunk.len() > MAX_CATALOG_BYTES {
            return Err(size_limit_error());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(RemoteCatalog::Modified { bytes, cache })
}

fn size_limit_error() -> CatalogError {
    CatalogError::InvalidCatalog(format!(
        "Catalog exceeds the {} MiB size limit.",
        MAX_CATALOG_BYTES / (1024 * 1024)
    ))
}

fn request_error(error: reqwest::Error) -> CatalogError {
    let message = if error.is_timeout() {
        "The catalog request timed out."
    } else if error.is_body() {
        "Could not read the catalog response."
    } else {
        "Could not reach the catalog server."
    };
    CatalogError::Unavailable(message.into())
}

#[cfg(test)]
pub(super) mod tests {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

    use super::*;

    pub(in crate::catalog) async fn local_response(
        response: &'static str,
        validators: Option<&Validators>,
    ) -> (Result<RemoteCatalog, CatalogError>, String) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = Url::parse(&format!("http://{}/catalog.json", listener.local_addr().unwrap())).unwrap();
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            socket.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
            let mut headers = String::new();
            let mut reader = BufReader::new(&mut socket);
            for line in (&mut reader).lines() {
                let line = line.unwrap();
                if line.is_empty() {
                    break;
                }
                headers.push_str(&line);
                headers.push('\n');
            }
            socket.write_all(response.as_bytes()).unwrap();
            headers.to_ascii_lowercase()
        });
        let client = Client::builder().no_proxy().build().unwrap();
        let result = fetch(&client, &url, validators).await;
        (result, server.join().unwrap())
    }

    #[test]
    fn cache_control_detects_only_a_no_store_directive() {
        for header in ["private, nO-sToRe , max-age=3600", "no-store"] {
            assert!(has_no_store(&HeaderValue::from_static(header)));
        }
        for header in [
            "no-cache, x-no-store",
            r#"no-cache="header1, no-store, header2", private"#,
            r#"extension="quoted \"value, no-store, end", max-age=60"#,
        ] {
            assert!(!has_no_store(&HeaderValue::from_static(header)));
        }
    }

    #[tokio::test]
    async fn sends_validators_and_handles_unchanged_catalog() {
        let headers = HeaderMap::from_iter([
            (ETAG, HeaderValue::from_static("\"version-one\"")),
            (
                LAST_MODIFIED,
                HeaderValue::from_static("Wed, 25 Nov 2026 00:00:00 GMT"),
            ),
        ]);
        let validators = Validators::from_headers(&headers);
        let (result, request) = local_response(
            "HTTP/1.1 304 Not Modified\r\nETag: \"version-one\"\r\nConnection: close\r\n\r\n",
            Some(&validators),
        )
        .await;
        assert!(request.contains("if-none-match: \"version-one\""));
        assert!(request.contains("if-modified-since: wed, 25 nov 2026 00:00:00 gmt"));
        assert!(matches!(result, Ok(RemoteCatalog::NotModified(_))));
    }

    #[tokio::test]
    async fn refuses_audio_payloads_large_responses_and_rejected_access() {
        for response in [
            "HTTP/1.1 200 OK\r\nContent-Type: audio/mpeg\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 8388609\r\nConnection: close\r\n\r\n",
        ] {
            let (result, _) = local_response(response, None).await;
            assert!(matches!(result, Err(CatalogError::InvalidCatalog(_))));
        }
        let (result, _) = local_response(
            "HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            None,
        )
        .await;
        assert!(matches!(
            result,
            Err(CatalogError::Rejected(StatusCode::FORBIDDEN))
        ));
    }
}
