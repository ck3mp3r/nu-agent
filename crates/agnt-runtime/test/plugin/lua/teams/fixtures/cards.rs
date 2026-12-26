//! The stub URL server the readiness tests poll: a listener on a loopback port
//! that answers every request and counts the requests it took.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use super::super::super::support::Result;

// region:    --- CardServer

/// A card server on a free loopback port, answering every request and counting
/// them: one request is one poll of one member's card.
#[cfg(unix)]
pub(crate) struct CardServer {
    base: String,
    requests: Arc<AtomicUsize>,
    stop: Arc<AtomicBool>,
}

#[cfg(unix)]
impl CardServer {
    /// Start the server on a loopback port of its own.
    pub(crate) fn start() -> Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        listener.set_nonblocking(true)?;
        let base = format!("http://{}", listener.local_addr()?);
        let requests = Arc::new(AtomicUsize::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let counted = Arc::clone(&requests);
        let halting = Arc::clone(&stop);
        std::thread::spawn(move || {
            while !halting.load(Ordering::Relaxed) {
                let Ok((mut stream, _)) = listener.accept() else {
                    std::thread::sleep(Duration::from_millis(2));
                    continue;
                };
                let _ = stream.set_nonblocking(false);
                let mut buffer = [0_u8; 512];
                let _ = stream.read(&mut buffer);
                counted.fetch_add(1, Ordering::Relaxed);
                let _ = stream.write_all(
                    b"HTTP/1.1 200 OK\r\ncontent-length: 0\r\nconnection: close\r\n\r\n",
                );
                let _ = stream.flush();
            }
        });
        Ok(Self {
            base,
            requests,
            stop,
        })
    }

    /// The address a member's URL file carries: the base every card hangs off.
    pub(crate) fn url(&self) -> &str {
        &self.base
    }

    /// How many requests the server has taken so far.
    pub(crate) fn requests(&self) -> usize {
        self.requests.load(Ordering::Relaxed)
    }

    /// A handle a helper thread can read the count from, while the test keeps the
    /// server alive.
    pub(crate) fn probe(&self) -> CardProbe {
        CardProbe {
            requests: Arc::clone(&self.requests),
        }
    }
}

/// A read of the card server's count, for a thread that waits on the poll.
#[cfg(unix)]
pub(crate) struct CardProbe {
    requests: Arc<AtomicUsize>,
}

#[cfg(unix)]
impl CardProbe {
    /// How many requests the server has taken so far.
    pub(crate) fn requests(&self) -> usize {
        self.requests.load(Ordering::Relaxed)
    }
}

#[cfg(unix)]
impl Drop for CardServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// An address nothing listens on: a listener opened for its port alone and then
/// dropped, so a request to it is refused.
#[cfg(unix)]
pub(crate) fn refusing_url() -> Result<String> {
    let port = TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
    Ok(format!("http://127.0.0.1:{port}"))
}

// endregion: --- CardServer
