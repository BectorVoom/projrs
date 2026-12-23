//! Remote files with a scripted client, and with a server on this computer.
//!
//! Each call must be the next one of the script, with the same address, offset, and
//! size. The sizes are calculated by hand from `NetworkFile::read` in
//! `PROJ/src/networkfilemanager.cpp`.

// Upstream: PROJ/test/unit/test_network.cpp

#![allow(clippy::panic, clippy::unwrap_used)]

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use projrs_core::chunk_store::{ChunkStore, FileProperties};
use projrs_grids::network::{NetworkClient, NetworkError, RemoteFiles, RemoteHandle};

// Upstream: test_network.cpp networking.simul_open_error and custom.
const URL: &str = "https://foo/grid.tif";
const SIZE: u64 = 10_000_000;
const LAST_MODIFIED: &str = "some_date";
const ETAG: &str = "some_etag";

/// One call the file is expected to make, with its answer.
#[derive(Debug)]
enum Step {
    Open {
        url: String,
        offset: u64,
        size: u64,
        data: Vec<u8>,
        headers: Vec<(String, String)>,
    },
    OpenFail {
        reason: String,
    },
    Read {
        offset: u64,
        size: u64,
        data: Vec<u8>,
        headers: Vec<(String, String)>,
    },
    ReadFail {
        reason: String,
    },
}

struct Inner {
    steps: Mutex<VecDeque<Step>>,
    failed: Mutex<bool>,
}

/// A client that only does what the script says.
struct ScriptedClient {
    inner: Arc<Inner>,
}

impl ScriptedClient {
    fn new(steps: Vec<Step>) -> Self {
        Self {
            inner: Arc::new(Inner {
                steps: Mutex::new(steps.into()),
                failed: Mutex::new(false),
            }),
        }
    }

    fn mismatch(&self) -> NetworkError {
        *self.inner.failed.lock().unwrap() = true;
        NetworkError::Open {
            url: URL.to_owned(),
            reason: "unexpected call".to_owned(),
        }
    }

    fn assert_done(&self) {
        assert!(!*self.inner.failed.lock().unwrap());
        assert!(self.inner.steps.lock().unwrap().is_empty());
    }
}

struct ScriptedHandle {
    client: Arc<Inner>,
    headers: Vec<(String, String)>,
}

impl RemoteHandle for ScriptedHandle {
    fn read_range(&mut self, offset: u64, size: u64) -> Result<Vec<u8>, NetworkError> {
        let step = self.client.steps.lock().unwrap().pop_front();
        match step {
            Some(Step::Read {
                offset: expected,
                size: expected_size,
                data,
                headers,
            }) if offset == expected && size == expected_size => {
                self.headers = headers;
                Ok(data)
            }
            Some(Step::ReadFail { reason }) => Err(NetworkError::Read {
                url: URL.to_owned(),
                offset,
                size,
                reason,
            }),
            _ => {
                *self.client.failed.lock().unwrap() = true;
                Err(NetworkError::Read {
                    url: URL.to_owned(),
                    offset,
                    size,
                    reason: "unexpected call".to_owned(),
                })
            }
        }
    }

    fn header(&self, name: &str) -> Option<String> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.clone())
    }
}

impl NetworkClient for ScriptedClient {
    fn open(
        &self,
        url: &str,
        offset: u64,
        size: u64,
    ) -> Result<(Box<dyn RemoteHandle>, Vec<u8>), NetworkError> {
        let step = self.inner.steps.lock().unwrap().pop_front();
        match step {
            Some(Step::Open {
                url: expected,
                offset: expected_offset,
                size: expected_size,
                data,
                headers,
            }) if url == expected && offset == expected_offset && size == expected_size => Ok((
                Box::new(ScriptedHandle {
                    client: Arc::clone(&self.inner),
                    headers,
                }),
                data,
            )),
            Some(Step::OpenFail { reason }) => Err(NetworkError::Open {
                url: url.to_owned(),
                reason,
            }),
            _ => Err(self.mismatch()),
        }
    }
}

/// The bytes of the file: `byte(i) = (i % 251) as u8`.
fn pattern(offset: u64, size: usize) -> Vec<u8> {
    (0..size)
        .map(|i| ((offset + i as u64) % 251) as u8)
        .collect()
}

fn open_headers(size: u64, last_modified: &str, etag: &str) -> Vec<(String, String)> {
    vec![
        ("Content-Range".to_owned(), format!("bytes 0-16383/{size}")),
        ("Last-Modified".to_owned(), last_modified.to_owned()),
        ("ETag".to_owned(), etag.to_owned()),
    ]
}

fn open_step(data_size: usize) -> Step {
    Step::Open {
        url: URL.to_owned(),
        offset: 0,
        size: 16384,
        data: pattern(0, data_size),
        headers: open_headers(SIZE, LAST_MODIFIED, ETAG),
    }
}

fn setup(
    steps: Vec<Step>,
    store: Option<Arc<dyn ChunkStore>>,
) -> (RemoteFiles, Arc<ScriptedClient>) {
    let client = Arc::new(ScriptedClient::new(steps));
    (RemoteFiles::new(client.clone(), store), client)
}

fn is_network_error(result: &Result<usize, projrs_grids::GridError>) -> bool {
    matches!(result, Err(projrs_grids::GridError::Network { .. }))
}

// The first read after opening asks for 17 chunks: 278528 / 16384 = 17.
// Upstream: test_network.cpp networking.custom.
#[test]
fn sequential_read_asks_for_all_missing_chunks() {
    let (files, client) = setup(
        vec![
            open_step(16384),
            Step::Read {
                offset: 524288,
                size: 278528,
                data: pattern(524288, 278528),
                headers: open_headers(SIZE, LAST_MODIFIED, ETAG),
            },
        ],
        None,
    );
    let file = files.open(URL).unwrap();
    assert_eq!(file.size().unwrap(), SIZE);
    let mut buffer = vec![0; 278528];
    assert_eq!(file.read_at(524288, &mut buffer).unwrap(), 278528);
    assert_eq!(buffer, pattern(524288, 278528));
    client.assert_done();
}

// A read that follows the last response asks for twice as many chunks:
// 17 becomes 34, so 34 * 16384 = 557056 bytes at offset 802816.
#[test]
fn consecutive_read_doubles_the_request() {
    let (files, client) = setup(
        vec![
            open_step(16384),
            Step::Read {
                offset: 524288,
                size: 278528,
                data: pattern(524288, 278528),
                headers: open_headers(SIZE, LAST_MODIFIED, ETAG),
            },
            Step::Read {
                offset: 802816,
                size: 557056,
                data: pattern(802816, 557056),
                headers: open_headers(SIZE, LAST_MODIFIED, ETAG),
            },
        ],
        None,
    );
    let file = files.open(URL).unwrap();
    let mut first = vec![0; 278528];
    assert_eq!(file.read_at(524288, &mut first).unwrap(), 278528);
    let mut second = vec![0; 100];
    assert_eq!(file.read_at(802816, &mut second).unwrap(), 100);
    assert_eq!(second, pattern(802816, 100));
    client.assert_done();
}

// A read elsewhere drops the guess: one chunk of 16384 bytes at 1638400.
#[test]
fn random_read_asks_for_one_chunk() {
    let (files, client) = setup(
        vec![
            open_step(16384),
            Step::Read {
                offset: 524288,
                size: 278528,
                data: pattern(524288, 278528),
                headers: open_headers(SIZE, LAST_MODIFIED, ETAG),
            },
            Step::Read {
                offset: 1638400,
                size: 16384,
                data: pattern(1638400, 16384),
                headers: open_headers(SIZE, LAST_MODIFIED, ETAG),
            },
        ],
        None,
    );
    let file = files.open(URL).unwrap();
    let mut first = vec![0; 278528];
    assert_eq!(file.read_at(524288, &mut first).unwrap(), 278528);
    let mut second = vec![0; 100];
    assert_eq!(file.read_at(1638400, &mut second).unwrap(), 100);
    assert_eq!(second, pattern(1638400, 100));
    client.assert_done();
}

// A request is at most 64 chunks. After it, a doubled request has 64 chunks again.
#[test]
fn a_request_has_a_largest_size() {
    let part = 64 * 16384;
    let read = |offset: u64| Step::Read {
        offset,
        size: part,
        data: pattern(offset, part as usize),
        headers: open_headers(SIZE, LAST_MODIFIED, ETAG),
    };
    let steps = vec![open_step(16384), read(16384), read(16384 + part)];
    let (files, client) = setup(steps, None);
    let file = files.open(URL).unwrap();
    let mut buffer = vec![0; 2 * part as usize];
    assert_eq!(file.read_at(16384, &mut buffer).unwrap(), buffer.len());
    assert_eq!(buffer, pattern(16384, buffer.len()));
    client.assert_done();
}

// A request ends before a chunk that is there. The next guess starts from the number of
// chunks that were asked for, not from the one that was planned.
#[test]
fn a_request_stops_at_known_chunks() {
    let read = |chunk: u64, count: u64| Step::Read {
        offset: chunk * 16384,
        size: count * 16384,
        data: pattern(chunk * 16384, count as usize * 16384),
        headers: open_headers(SIZE, LAST_MODIFIED, ETAG),
    };
    // Chunk 14 is known. From chunk 11 on, 4 chunks are planned, but 3 are missing.
    let steps = vec![
        open_step(16384),
        read(14, 1),
        read(9, 2),
        read(11, 3),
        read(15, 1),
    ];
    let (files, client) = setup(steps, None);
    let file = files.open(URL).unwrap();
    let mut byte = [0];
    let mut two = vec![0; 2 * 16384];
    file.read_at(14 * 16384, &mut byte).unwrap();
    file.read_at(9 * 16384, &mut two).unwrap();
    file.read_at(11 * 16384, &mut byte).unwrap();
    // The last response ended at chunk 14, so this is not the next place.
    file.read_at(15 * 16384, &mut byte).unwrap();
    client.assert_done();
}

// Upstream: test_network.cpp networking.simul_open_error.
#[test]
fn open_error_is_a_network_error() {
    let (files, client) = setup(
        vec![Step::OpenFail {
            reason: "Cannot open file".to_owned(),
        }],
        None,
    );
    let result = files.open(URL);
    assert!(matches!(
        result,
        Err(projrs_grids::GridError::Network { .. })
    ));
    client.assert_done();
}

// Upstream: test_network.cpp networking.simul_read_range_error.
#[test]
fn read_range_error_is_a_network_error() {
    let (files, client) = setup(
        vec![
            open_step(956),
            Step::ReadFail {
                reason: "read range error".to_owned(),
            },
        ],
        None,
    );
    let file = files.open(URL).unwrap();
    let mut buffer = vec![0; 278528];
    assert!(is_network_error(&file.read_at(524288, &mut buffer)));
    client.assert_done();
}

// Upstream: test_network.cpp networking.simul_short_range_response.
#[test]
fn short_response_is_a_network_error() {
    let (files, client) = setup(
        vec![
            open_step(16384),
            Step::Read {
                offset: 524288,
                size: 16384,
                data: pattern(524288, 100),
                headers: open_headers(SIZE, LAST_MODIFIED, ETAG),
            },
        ],
        None,
    );
    let file = files.open(URL).unwrap();
    let mut buffer = vec![0; 100];
    assert!(is_network_error(&file.read_at(524288, &mut buffer)));
    client.assert_done();
}

#[test]
fn empty_response_is_a_network_error() {
    let (files, client) = setup(
        vec![
            open_step(16384),
            Step::Read {
                offset: 524288,
                size: 16384,
                data: Vec::new(),
                headers: open_headers(SIZE, LAST_MODIFIED, ETAG),
            },
        ],
        None,
    );
    let file = files.open(URL).unwrap();
    let mut buffer = vec![0; 100];
    assert!(is_network_error(&file.read_at(524288, &mut buffer)));
    client.assert_done();
}

// Upstream: test_network.cpp networking.simul_file_change_while_opened.
#[test]
fn changed_file_is_reported_and_opened_again() {
    let changed = "some_date CHANGED!!!!";
    let (files, client) = setup(
        vec![
            open_step(16384),
            Step::Read {
                offset: 524288,
                size: 278528,
                data: pattern(524288, 278528),
                headers: open_headers(SIZE, changed, ETAG),
            },
            Step::Open {
                url: URL.to_owned(),
                offset: 0,
                size: 16384,
                data: pattern(0, 16384),
                headers: open_headers(SIZE, changed, ETAG),
            },
        ],
        None,
    );
    let file = files.open(URL).unwrap();
    assert!(!file.has_changed());
    let mut buffer = vec![0; 278528];
    assert_eq!(file.read_at(524288, &mut buffer).unwrap(), 278528);
    assert_eq!(buffer, pattern(524288, 278528));
    assert!(file.has_changed());
    assert_eq!(file.size().unwrap(), SIZE);
    // The properties changed, so opening again goes to the network.
    let again = files.open(URL).unwrap();
    assert!(!again.has_changed());
    let mut header = vec![0; 10];
    assert_eq!(again.read_at(0, &mut header).unwrap(), 10);
    assert_eq!(header, pattern(0, 10));
    client.assert_done();
}

#[test]
fn reads_at_the_end_are_short_or_empty() {
    let (files, client) = setup(vec![open_step(16384)], None);
    let file = files.open(URL).unwrap();
    let mut buffer = vec![0; 10];
    assert_eq!(file.read_at(SIZE, &mut buffer).unwrap(), 0);
    assert_eq!(file.read_at(SIZE + 100, &mut buffer).unwrap(), 0);
    let mut empty = Vec::new();
    assert_eq!(file.read_at(0, &mut empty).unwrap(), 0);
    client.assert_done();
}

/// A store in memory, for the tests.
#[derive(Default)]
struct MemoryStore {
    chunks: Mutex<HashMap<(String, u64), Vec<u8>>>,
    properties: Mutex<HashMap<String, FileProperties>>,
}

impl ChunkStore for MemoryStore {
    fn chunk(&self, url: &str, chunk: u64) -> Option<Vec<u8>> {
        self.chunks
            .lock()
            .unwrap()
            .get(&(url.to_owned(), chunk))
            .cloned()
    }

    fn put_chunk(&self, url: &str, chunk: u64, data: &[u8]) {
        self.chunks
            .lock()
            .unwrap()
            .insert((url.to_owned(), chunk), data.to_vec());
    }

    fn properties(&self, url: &str) -> Option<FileProperties> {
        self.properties.lock().unwrap().get(url).cloned()
    }

    fn put_properties(&self, url: &str, properties: &FileProperties) {
        self.properties
            .lock()
            .unwrap()
            .insert(url.to_owned(), properties.clone());
    }
}

/// A store that keeps nothing, for the tests.
struct NoStore;

impl ChunkStore for NoStore {
    fn chunk(&self, _url: &str, _chunk: u64) -> Option<Vec<u8>> {
        None
    }

    fn put_chunk(&self, _url: &str, _chunk: u64, _data: &[u8]) {}

    fn properties(&self, _url: &str) -> Option<FileProperties> {
        None
    }

    fn put_properties(&self, _url: &str, _properties: &FileProperties) {}
}

#[test]
fn chunks_and_properties_come_from_the_store() {
    let store = Arc::new(MemoryStore::default());
    let (files, client) = setup(
        vec![
            open_step(16384),
            Step::Read {
                offset: 524288,
                size: 278528,
                data: pattern(524288, 278528),
                headers: open_headers(SIZE, LAST_MODIFIED, ETAG),
            },
        ],
        Some(store.clone()),
    );
    let file = files.open(URL).unwrap();
    let mut buffer = vec![0; 278528];
    assert_eq!(file.read_at(524288, &mut buffer).unwrap(), 278528);
    assert_eq!(buffer, pattern(524288, 278528));
    client.assert_done();
    // The same store answers again, with a client that cannot be reached.
    let failing = Arc::new(ScriptedClient::new(Vec::new()));
    let again = RemoteFiles::new(failing.clone(), Some(store));
    let file = again.open(URL).unwrap();
    assert_eq!(file.size().unwrap(), SIZE);
    let mut buffer = vec![0; 278528];
    assert_eq!(file.read_at(524288, &mut buffer).unwrap(), 278528);
    assert_eq!(buffer, pattern(524288, 278528));
    failing.assert_done();
}

#[test]
fn a_failing_store_does_not_stop_a_read() {
    let (files, client) = setup(
        vec![
            open_step(16384),
            Step::Read {
                offset: 524288,
                size: 16384,
                data: pattern(524288, 16384),
                headers: open_headers(SIZE, LAST_MODIFIED, ETAG),
            },
        ],
        Some(Arc::new(NoStore)),
    );
    let file = files.open(URL).unwrap();
    let mut buffer = vec![0; 100];
    assert_eq!(file.read_at(524288, &mut buffer).unwrap(), 100);
    assert_eq!(buffer, pattern(524288, 100));
    client.assert_done();
}

/// A client that answers every range with the pattern, for the thread test.
struct PatternClient;

struct PatternHandle;

impl RemoteHandle for PatternHandle {
    fn read_range(&mut self, offset: u64, size: u64) -> Result<Vec<u8>, NetworkError> {
        let size = usize::try_from(size).unwrap_or(usize::MAX);
        Ok(pattern(offset, size))
    }

    fn header(&self, name: &str) -> Option<String> {
        if name.eq_ignore_ascii_case("Content-Range") {
            Some(format!("bytes 0-16383/{SIZE}"))
        } else {
            None
        }
    }
}

impl NetworkClient for PatternClient {
    fn open(
        &self,
        _url: &str,
        offset: u64,
        size: u64,
    ) -> Result<(Box<dyn RemoteHandle>, Vec<u8>), NetworkError> {
        let size = usize::try_from(size).unwrap_or(usize::MAX);
        Ok((Box::new(PatternHandle), pattern(offset, size)))
    }
}

#[cfg(feature = "network")]
mod http_tests {
    //! A tiny HTTP server on this machine, with support for ranges.
    //!
    //! Upstream reaches a test server over the network for its `curl_*`
    //! tests; these tests reach a server on 127.0.0.1 instead.

    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    use std::thread;
    use std::time::Duration;

    use projrs_grids::network::{HttpClient, RemoteFiles};

    const CONTENT_SIZE: usize = 200_000;

    #[derive(Clone, Copy)]
    enum Mode {
        /// Answer ranges with 206.
        Normal,
        /// Answer every range with 200 and the whole file.
        IgnoreRange,
        /// Answer every range with 200 and few bytes from the start.
        OldServer,
        /// Answer every request with 404.
        NotFound,
        /// Answer with the right bytes but a `Content-Range` that starts at 0.
        ShiftedStart,
        /// Answer the first request with 503, then work as usual.
        Flaky,
    }

    struct Server {
        url: String,
        stop: Arc<AtomicBool>,
        seen_user_agent: Arc<Mutex<Vec<String>>>,
        requests: Arc<AtomicUsize>,
    }

    impl Server {
        fn start(mode: Mode) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!("http://{}/grid.tif", listener.local_addr().unwrap());
            listener.set_nonblocking(true).unwrap();
            let stop = Arc::new(AtomicBool::new(false));
            let seen_user_agent = Arc::new(Mutex::new(Vec::new()));
            let requests = Arc::new(AtomicUsize::new(0));
            let worker = Worker {
                listener,
                mode,
                stop: Arc::clone(&stop),
                seen_user_agent: Arc::clone(&seen_user_agent),
                requests: Arc::clone(&requests),
            };
            thread::spawn(move || worker.run());
            Self {
                url,
                stop,
                seen_user_agent,
                requests,
            }
        }

        fn files(&self) -> RemoteFiles {
            RemoteFiles::new(Arc::new(HttpClient::new()), None)
        }
    }

    impl Drop for Server {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Relaxed);
        }
    }

    struct Worker {
        listener: TcpListener,
        mode: Mode,
        stop: Arc<AtomicBool>,
        seen_user_agent: Arc<Mutex<Vec<String>>>,
        requests: Arc<AtomicUsize>,
    }

    impl Worker {
        fn run(&self) {
            while !self.stop.load(Ordering::Relaxed) {
                match self.listener.accept() {
                    Ok((stream, _)) => self.answer(stream),
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => return,
                }
            }
        }

        fn answer(&self, mut stream: std::net::TcpStream) {
            // On macOS and Windows, the stream takes this setting from the listener.
            let _ = stream.set_nonblocking(false);
            let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
            let mut request = Vec::new();
            let mut chunk = [0; 4096];
            loop {
                match stream.read(&mut chunk) {
                    Ok(0) | Err(_) => break,
                    Ok(read) => {
                        request.extend_from_slice(&chunk[..read]);
                        if request.len() > 65536 || find_header_end(&request).is_some() {
                            break;
                        }
                    }
                }
            }
            let text = String::from_utf8_lossy(&request);
            let range = text
                .lines()
                .skip(1)
                .filter_map(|line| line.split_once(':'))
                .find(|(name, _)| name.eq_ignore_ascii_case("Range"))
                .and_then(|(_, value)| parse_range(value));
            if let Some((_, value)) = text
                .lines()
                .skip(1)
                .filter_map(|line| line.split_once(':'))
                .find(|(name, _)| name.eq_ignore_ascii_case("User-Agent"))
            {
                self.seen_user_agent
                    .lock()
                    .unwrap()
                    .push(value.trim().to_owned());
            }
            let served = self.requests.fetch_add(1, Ordering::Relaxed);
            let content = super::pattern(0, CONTENT_SIZE);
            let reply = match self.mode {
                Mode::NotFound => response(404, "Not Found", &[], &[]),
                Mode::Flaky if served == 0 => response(503, "Service Unavailable", &[], &[]),
                Mode::OldServer if served > 0 => response(200, "OK", &[], &content[..50]),
                _ => {
                    let (start, end) = match (self.mode, range) {
                        (Mode::IgnoreRange, _) | (_, None) => (0, CONTENT_SIZE - 1),
                        (_, Some((start, end))) => {
                            (start.min(CONTENT_SIZE - 1), end.min(CONTENT_SIZE - 1))
                        }
                    };
                    let body = &content[start..=end];
                    let reported_start = match self.mode {
                        Mode::ShiftedStart => 0,
                        _ => start,
                    };
                    let headers = [
                        (
                            "Content-Range".to_owned(),
                            format!("bytes {reported_start}-{end}/{CONTENT_SIZE}"),
                        ),
                        ("Last-Modified".to_owned(), "some_date".to_owned()),
                        ("ETag".to_owned(), "some_etag".to_owned()),
                    ];
                    response(206, "Partial Content", &headers, body)
                }
            };
            let _ = stream.write_all(&reply);
        }
    }

    fn find_header_end(request: &[u8]) -> Option<usize> {
        request.windows(4).position(|window| window == b"\r\n\r\n")
    }

    /// The `a` and `b` of `bytes=a-b`, or nothing.
    fn parse_range(value: &str) -> Option<(usize, usize)> {
        let range = value.trim().strip_prefix("bytes=")?;
        let (start, end) = range.split_once('-')?;
        Some((start.trim().parse().ok()?, end.trim().parse().ok()?))
    }

    fn response(status: u16, reason: &str, headers: &[(String, String)], body: &[u8]) -> Vec<u8> {
        let mut reply = format!(
            "HTTP/1.1 {status} {reason}\r\nContent-Length: {}\r\nConnection: close\r\n",
            body.len()
        );
        for (name, value) in headers {
            reply.push_str(name);
            reply.push_str(": ");
            reply.push_str(value);
            reply.push_str("\r\n");
        }
        reply.push_str("\r\n");
        let mut bytes = reply.into_bytes();
        bytes.extend_from_slice(body);
        bytes
    }

    fn user_agent() -> String {
        format!("projrs {}", env!("CARGO_PKG_VERSION"))
    }

    // Upstream: test_network.cpp networking.curl_hgridshift, without the grid.
    #[test]
    fn http_opens_and_reads_ranges() {
        let server = Server::start(Mode::Normal);
        let files = server.files();
        let file = files.open(&server.url).unwrap();
        assert_eq!(file.size().unwrap(), CONTENT_SIZE as u64);
        let mut first = vec![0; 16384];
        assert_eq!(file.read_at(0, &mut first).unwrap(), 16384);
        assert_eq!(first, super::pattern(0, 16384));
        // Chunks 6 to 9 hold the missing bytes: 4 * 16384 = 65536 at 98304.
        let mut middle = vec![0; 50000];
        assert_eq!(file.read_at(100_000, &mut middle).unwrap(), 50000);
        assert_eq!(middle, super::pattern(100_000, 50000));
        // Every request carries the user agent, and nothing else personal.
        for agent in server.seen_user_agent.lock().unwrap().iter() {
            assert_eq!(agent, &user_agent());
        }
        assert!(!server.seen_user_agent.lock().unwrap().is_empty());
    }

    #[test]
    fn http_retries_a_503() {
        let server = Server::start(Mode::Flaky);
        let files = server.files();
        let file = files.open(&server.url).unwrap();
        assert_eq!(file.size().unwrap(), CONTENT_SIZE as u64);
        assert!(server.requests.load(Ordering::Relaxed) >= 2);
    }

    // Upstream: test_network.cpp networking.curl_invalid_resource, without the grid.
    #[test]
    fn http_missing_file_is_an_error() {
        let server = Server::start(Mode::NotFound);
        let files = server.files();
        assert!(matches!(
            files.open(&server.url),
            Err(projrs_grids::GridError::Network { .. })
        ));
        assert_eq!(server.requests.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn http_server_ignoring_range_is_an_error() {
        let server = Server::start(Mode::IgnoreRange);
        let files = server.files();
        assert!(matches!(
            files.open(&server.url),
            Err(projrs_grids::GridError::Network { .. })
        ));
    }

    #[test]
    fn http_wrong_start_is_an_error() {
        for mode in [Mode::ShiftedStart, Mode::OldServer] {
            check_wrong_start(mode);
        }
    }

    fn check_wrong_start(mode: Mode) {
        let server = Server::start(mode);
        let files = server.files();
        let file = files.open(&server.url).unwrap();
        let mut buffer = vec![0; 100];
        assert!(matches!(
            // The last chunk has less than 100 bytes, so that a short answer is enough.
            file.read_at(196_608 + 3342, &mut buffer),
            Err(projrs_grids::GridError::Network { .. })
        ));
    }
}

#[test]
fn threads_read_one_file_at_once() {
    use std::thread;
    let files = RemoteFiles::new(Arc::new(PatternClient), None);
    let file = files.open(URL).unwrap();
    let mut threads = Vec::new();
    for thread in 0..8u64 {
        let file = Arc::clone(&file);
        threads.push(thread::spawn(move || {
            let offset = thread * 100_000;
            let mut buffer = vec![0; 1000];
            assert_eq!(file.read_at(offset, &mut buffer).unwrap(), 1000);
            assert_eq!(buffer, pattern(offset, 1000));
        }));
    }
    for thread in threads {
        thread.join().unwrap();
    }
}
