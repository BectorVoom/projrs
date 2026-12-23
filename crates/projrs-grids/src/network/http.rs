// Upstream: PROJ/src/networkfilemanager.cpp

//! The default network client, with HTTP range requests.
//!
//! The client is only built with the feature `network`.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use super::client::{NetworkClient, NetworkError, RemoteHandle};

/// How long the first retry waits.
const MIN_RETRY_DELAY_MS: f64 = 500.0;

/// A longer wait means the server keeps failing, so the client gives up.
const MAX_RETRY_DELAY_MS: f64 = 60_000.0;

/// How long `connect` may take by default.
const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// Headers and content.
type Answer = (Vec<(String, String)>, Vec<u8>);

/// Reads remote files through HTTP range requests.
pub struct HttpClient {
    agent: ureq::Agent,
}

impl HttpClient {
    /// Starts the options for a client.
    #[must_use]
    pub fn builder() -> HttpClientBuilder {
        HttpClientBuilder::default()
    }

    /// A client with the default options.
    #[must_use]
    pub fn new() -> Self {
        Self {
            agent: default_agent(None, DEFAULT_CONNECT_TIMEOUT, None),
        }
    }

    fn fetch(&self, url: &str, offset: u64, size: u64) -> Result<Answer, NetworkError> {
        if size == 0 {
            return Ok((Vec::new(), Vec::new()));
        }
        let Some(end) = offset.checked_add(size - 1) else {
            return Err(read_error(url, offset, size, "the range is too large"));
        };
        let range = format!("bytes={offset}-{end}");
        let mut delay = MIN_RETRY_DELAY_MS;
        loop {
            match try_fetch(&self.agent, url, &range, offset, size) {
                Ok(done) => return Ok(done),
                Err(Pending::Retry {
                    status,
                    body,
                    transport,
                }) => {
                    let next = retry_delay_ms(status, &body, &transport, delay);
                    if next <= 0.0 || next >= MAX_RETRY_DELAY_MS {
                        return Err(status_error(url, offset, size, status, &body, &transport));
                    }
                    std::thread::sleep(Duration::from_millis(next as u64));
                    delay = next;
                }
                Err(Pending::Fail(error)) => return Err(error),
            }
        }
    }
}

impl Default for HttpClient {
    fn default() -> Self {
        Self::new()
    }
}

impl NetworkClient for HttpClient {
    fn open(
        &self,
        url: &str,
        offset: u64,
        size: u64,
    ) -> Result<(Box<dyn RemoteHandle>, Vec<u8>), NetworkError> {
        let (headers, data) = self.fetch(url, offset, size)?;
        let handle = HttpHandle {
            agent: self.agent.clone(),
            url: url.to_owned(),
            headers,
        };
        Ok((Box::new(handle), data))
    }
}

impl std::fmt::Debug for HttpClient {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("HttpClient").finish_non_exhaustive()
    }
}

/// Options for an [`HttpClient`].
pub struct HttpClientBuilder {
    ca_bundle: Option<PathBuf>,
    connect_timeout: Duration,
    global_timeout: Option<Duration>,
}

impl HttpClientBuilder {
    /// Reads the certificates for TLS from this file, in PEM format.
    #[must_use]
    pub fn ca_bundle(mut self, path: PathBuf) -> Self {
        self.ca_bundle = Some(path);
        self
    }

    /// How long `connect` may take.
    #[must_use]
    pub const fn connect_timeout(mut self, timeout: Duration) -> Self {
        self.connect_timeout = timeout;
        self
    }

    /// How long one request with its retries may take. Nothing by default.
    #[must_use]
    pub const fn global_timeout(mut self, timeout: Option<Duration>) -> Self {
        self.global_timeout = timeout;
        self
    }

    /// Builds the client.
    ///
    /// # Errors
    /// Returns an error if the CA bundle cannot be read.
    pub fn build(self) -> Result<HttpClient, NetworkError> {
        let roots = match self.ca_bundle {
            None => None,
            Some(path) => Some(read_ca_bundle(&path)?),
        };
        Ok(HttpClient {
            agent: default_agent(roots, self.connect_timeout, self.global_timeout),
        })
    }
}

impl Default for HttpClientBuilder {
    fn default() -> Self {
        Self {
            ca_bundle: None,
            connect_timeout: DEFAULT_CONNECT_TIMEOUT,
            global_timeout: None,
        }
    }
}

impl std::fmt::Debug for HttpClientBuilder {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("HttpClientBuilder")
            .field("ca_bundle", &self.ca_bundle)
            .field("connect_timeout", &self.connect_timeout)
            .field("global_timeout", &self.global_timeout)
            .finish()
    }
}

/// An open remote file. The headers are those of the last response.
struct HttpHandle {
    agent: ureq::Agent,
    url: String,
    headers: Vec<(String, String)>,
}

impl RemoteHandle for HttpHandle {
    fn read_range(&mut self, offset: u64, size: u64) -> Result<Vec<u8>, NetworkError> {
        let client = HttpClient {
            agent: self.agent.clone(),
        };
        let (headers, data) = client.fetch(&self.url, offset, size)?;
        self.headers = headers;
        Ok(data)
    }

    fn header(&self, name: &str) -> Option<String> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.clone())
    }
}

/// One try of a range request.
enum Pending {
    Retry {
        status: Option<u16>,
        body: Vec<u8>,
        transport: String,
    },
    Fail(NetworkError),
}

fn try_fetch(
    agent: &ureq::Agent,
    url: &str,
    range: &str,
    offset: u64,
    size: u64,
) -> Result<Answer, Pending> {
    let mut response = match agent.get(url).header("Range", range).call() {
        Ok(response) => response,
        Err(error) => {
            return Err(Pending::Retry {
                status: None,
                body: Vec::new(),
                transport: error.to_string(),
            });
        }
    };
    let status = response.status().as_u16();
    let headers: Vec<(String, String)> = response
        .headers()
        .iter()
        .map(|(name, value)| {
            (
                name.as_str().to_owned(),
                String::from_utf8_lossy(value.as_bytes()).into_owned(),
            )
        })
        .collect();
    let mut data = Vec::new();
    let read = {
        use std::io::Read as _;
        let reader = response.body_mut().with_config().reader();
        // One byte more than asked shows a server that ignores the range.
        reader.take(size.saturating_add(1)).read_to_end(&mut data)
    };
    if let Err(error) = read {
        return Err(Pending::Retry {
            status: Some(status),
            body: Vec::new(),
            transport: error.to_string(),
        });
    }
    if !(200..300).contains(&status) {
        return Err(Pending::Retry {
            status: Some(status),
            body: data,
            transport: String::new(),
        });
    }
    // A server that ignores the range sends the file from its start.
    if range_start(&headers).unwrap_or(0) != offset {
        return Err(Pending::Fail(read_error(
            url,
            offset,
            size,
            "the server sent other bytes than asked",
        )));
    }
    if (data.len() as u64) > size {
        return Err(Pending::Fail(read_error(
            url,
            offset,
            size,
            "the server sent more bytes than asked",
        )));
    }
    Ok((headers, data))
}

/// The start of a `Content-Range` header such as `bytes 2-4/10`, or nothing.
fn range_start(headers: &[(String, String)]) -> Option<u64> {
    let value = headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("Content-Range"))?;
    let after_space = value.1.split(' ').nth(1).unwrap_or(&value.1);
    after_space.split('-').next()?.trim().parse().ok()
}

/// How long to wait before the next try, following upstream's
/// `GetNewRetryDelay`. Nothing (0) means the request must fail.
fn retry_delay_ms(status: Option<u16>, body: &[u8], transport: &str, old_ms: f64) -> f64 {
    let retry = matches!(status, Some(429) | Some(500) | Some(502) | Some(503) | Some(504))
        // Some servers send their timeouts as error 400.
        || (status == Some(400) && String::from_utf8_lossy(body).contains("RequestTimeout"))
        || transport.contains("Connection reset by peer")
        || transport.contains("Connection timed out")
        || transport.contains("SSL connection timeout");
    if retry {
        // An exponential backoff of 2 with some jitter, as upstream does.
        old_ms * (2.0 + jitter() * 0.5)
    } else {
        0.0
    }
}

/// A number from 0 (included) to 1 (excluded). The values do not need to be
/// unpredictable, only different from call to call.
fn jitter() -> f64 {
    static STATE: AtomicU64 = AtomicU64::new(0x9E37_79B9_7F4A_7C15);
    let mut bits = STATE.fetch_add(0x9E37_79B9_7F4A_7C15, Ordering::Relaxed);
    bits ^= bits >> 12;
    bits ^= bits << 25;
    bits ^= bits >> 27;
    ((bits >> 11) as f64) / ((1_u64 << 53) as f64)
}

fn default_agent(
    roots: Option<ureq::tls::RootCerts>,
    connect_timeout: Duration,
    global_timeout: Option<Duration>,
) -> ureq::Agent {
    let mut builder = ureq::Agent::config_builder()
        .user_agent(format!("projrs {}", env!("CARGO_PKG_VERSION")))
        .max_redirects(10)
        .http_status_as_error(false)
        .timeout_connect(Some(connect_timeout))
        .timeout_global(global_timeout);
    if let Some(roots) = roots {
        builder = builder.tls_config(ureq::tls::TlsConfig::builder().root_certs(roots).build());
    }
    ureq::Agent::new_with_config(builder.build())
}

fn read_ca_bundle(path: &std::path::Path) -> Result<ureq::tls::RootCerts, NetworkError> {
    let content = std::fs::read(path).map_err(|error| NetworkError::Setup {
        reason: format!("cannot read the CA bundle {}: {error}", path.display()),
    })?;
    let mut certificates = Vec::new();
    for item in ureq::tls::parse_pem(&content) {
        match item {
            Ok(ureq::tls::PemItem::Certificate(certificate)) => certificates.push(certificate),
            Ok(_) => {}
            Err(error) => {
                return Err(NetworkError::Setup {
                    reason: format!("cannot parse the CA bundle {}: {error}", path.display()),
                });
            }
        }
    }
    if certificates.is_empty() {
        return Err(NetworkError::Setup {
            reason: format!("the CA bundle {} holds no certificate", path.display()),
        });
    }
    Ok(ureq::tls::RootCerts::new_with_certs(&certificates))
}

fn read_error(url: &str, offset: u64, size: u64, reason: &str) -> NetworkError {
    NetworkError::Read {
        url: url.to_owned(),
        offset,
        size,
        reason: reason.to_owned(),
    }
}

fn status_error(
    url: &str,
    offset: u64,
    size: u64,
    status: Option<u16>,
    body: &[u8],
    transport: &str,
) -> NetworkError {
    let reason = if transport.is_empty() {
        match status {
            Some(status) => format!("HTTP error {status}: {}", String::from_utf8_lossy(body)),
            None => "the server cannot be reached".to_owned(),
        }
    } else {
        transport.to_owned()
    };
    read_error(url, offset, size, reason.trim())
}
