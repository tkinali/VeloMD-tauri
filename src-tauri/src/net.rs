//! The only thing VeloMD fetches from the web: pictures of the document at `http(s)` addresses.
//! They are kept on disk for a week, so reopening a README does not ask the server again.

use std::{
    fs,
    hash::{Hash, Hasher},
    io,
    path::PathBuf,
    time::{Duration, SystemTime},
};

/// Biggest picture taken (bytes).
pub const MAX_BYTES: u64 = 12 * 1024 * 1024;
const FRESH: Duration = Duration::from_secs(7 * 24 * 3600);

/// `$VELOMD_CACHE_DIR`, else the user's cache folder.
fn cache_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("VELOMD_CACHE_DIR") {
        return PathBuf::from(dir);
    }
    dirs::cache_dir().unwrap_or_else(std::env::temp_dir).join("velomd").join("images")
}

fn cache_file(url: &str) -> PathBuf {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    url.hash(&mut h);
    cache_dir().join(format!("{:016x}", h.finish()))
}

fn cached(url: &str) -> Option<Vec<u8>> {
    let path = cache_file(url);
    let age = SystemTime::now().duration_since(fs::metadata(&path).ok()?.modified().ok()?).ok()?;
    (age < FRESH).then(|| fs::read(path).ok()).flatten()
}

fn store(url: &str, bytes: &[u8]) -> io::Result<()> {
    let path = cache_file(url);
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    crate::fsx::atomic_write(&path, bytes)
}

/// The bytes at `url` (blocking: run it on a worker). Only `http` and `https`; redirects are
/// followed; an answer other than 2xx, a slow server or a body over [`MAX_BYTES`] is an error.
pub fn fetch(url: &str) -> Result<Vec<u8>, String> {
    let lower = url.to_ascii_lowercase();
    if !(lower.starts_with("http://") || lower.starts_with("https://")) {
        return Err("not a web address".to_owned());
    }
    if let Some(bytes) = cached(url) {
        return Ok(bytes);
    }
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .user_agent(format!("VeloMD/{}", env!("CARGO_PKG_VERSION")))
        .build()
        .into();
    let mut response = agent.get(url).call().map_err(|e| e.to_string())?;
    let bytes = response.body_mut().with_config().limit(MAX_BYTES).read_to_vec().map_err(|e| e.to_string())?;
    if bytes.is_empty() {
        return Err("empty answer".to_owned());
    }
    let _ = store(url, &bytes); // (a cache that cannot be written is only slower)
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use std::{
        io::{Read, Write},
        net::TcpListener,
    };

    use super::*;

    /// A one-shot web server on localhost answering every request with `body`.
    fn serve(status: &'static str, body: &'static [u8], requests: usize) -> (String, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/pic.png", listener.local_addr().unwrap());
        let handle = std::thread::spawn(move || {
            for _ in 0..requests {
                let Ok((mut stream, _)) = listener.accept() else { return };
                let mut buf = [0u8; 2048];
                let _ = stream.read(&mut buf);
                let head = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(body);
            }
        });
        (url, handle)
    }

    fn private_cache(tag: &str) {
        let dir = std::env::temp_dir().join(format!("velomd-net-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        // SAFETY: tests of this module set it before any request; they use distinct servers/URLs.
        unsafe { std::env::set_var("VELOMD_CACHE_DIR", &dir) };
    }

    #[test]
    fn a_picture_is_fetched_once_and_then_read_from_the_cache() {
        private_cache("a");
        let (url, server) = serve("200 OK", b"PICTURE", 1);
        assert_eq!(fetch(&url).unwrap(), b"PICTURE");
        server.join().unwrap();
        // The server is gone: the second read must come from the disk.
        assert_eq!(fetch(&url).unwrap(), b"PICTURE");
    }

    #[test]
    fn errors_and_foreign_schemes_are_refused() {
        let (url, server) = serve("404 Not Found", b"nope", 1);
        assert!(fetch(&url).is_err());
        server.join().unwrap();
        assert!(fetch("file:///etc/passwd").is_err());
        assert!(fetch("ftp://example.com/x.png").is_err());
        assert!(fetch("http://127.0.0.1:1/x.png").is_err(), "a closed port is an error, not a hang");
    }
}
