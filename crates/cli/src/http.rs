//! A small HTTP server for one person on this machine.
//!
//! Every connection has a thread of its own. A browser opens a handful at the same moment and keeps them for minutes,
//! so none may wait for another one to end.

use std::borrow::Cow;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// The longest head of a request; browsers send about one thousandth of it.
const HEAD: u64 = 64 << 10;
/// Connections at the same time. A page has six.
const MOST: usize = 256;
/// How long a connection may wait for its next request, and how long one that has begun may stand still.
const IDLE: Duration = Duration::from_secs(60);
/// When a client has asked nothing for so long, the memory that its last answer took goes back to the system.
const REST: Duration = Duration::from_secs(2);
const STILL: Duration = Duration::from_secs(20);

pub struct Request<'a> {
    pub method: String,
    pub path: String,
    pub query: String,
    /// HTTP/1.0, whose connections end after one answer unless the client asks for more.
    old: bool,
    headers: Vec<(String, String)>,
    /// What is left of the body, and where it comes from.
    left: u64,
    from: &'a mut BufReader<TcpStream>,
    /// The client waits for a word before it sends the body.
    asks: bool,
}

impl Request<'_> {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|h| h.0.eq_ignore_ascii_case(name)).map(|h| h.1.as_str())
    }

    /// The body, or the answer to give if it is longer than `most` or does not come.
    pub fn body(&mut self, most: u64) -> Result<Vec<u8>, Reply> {
        if self.left > most {
            return Err(Reply::text(413, "the request is too large"));
        }
        let short = |_| Reply::text(400, "the request ends before its body does");
        if self.asks && self.left > 0 {
            self.from.get_mut().write_all(b"HTTP/1.1 100 Continue\r\n\r\n").map_err(short)?;
        }
        let mut b = vec![0; self.left as usize];
        self.from.read_exact(&mut b).map_err(short)?;
        self.left = 0;
        Ok(b)
    }

    /// Something that tells, also from other threads, whether the client has gone.
    pub fn watch(&self) -> Watch<'_> {
        Watch { from: self.from.get_ref(), since: Instant::now(), seen: Mutex::new(0), gone: AtomicBool::new(false) }
    }
}

/// A connection, to look at while an answer is in the making. Any number of threads may ask it at any time.
///
/// It has no handle of its own: Windows would hand that on to every program that is started meanwhile, and break the connection when such
/// a program is ended.
pub struct Watch<'a> {
    from: &'a TcpStream,
    since: Instant,
    /// When somebody looked last, in milliseconds.
    seen: Mutex<u64>,
    gone: AtomicBool,
}

impl Watch<'_> {
    pub fn gone(&self) -> bool {
        if self.gone.load(Ordering::Relaxed) {
            return true;
        }
        // One thread looks, now and then. Of two at once the first would make the connection wait again before the second has looked.
        let Ok(mut last) = self.seen.try_lock() else { return false };
        let now = self.since.elapsed().as_millis() as u64;
        if now < *last + 200 {
            return false;
        }
        *last = now;
        let gone = self.look();
        self.gone.store(gone, Ordering::Relaxed);
        gone
    }

    fn look(&self) -> bool {
        let s = self.from;
        // A look must not wait. Nobody else reads or writes until the answer is there.
        if s.set_nonblocking(true).is_err() {
            return true;
        }
        let r = s.peek(&mut [0]);
        let _ = s.set_nonblocking(false);
        match r {
            // The other side has closed.
            Ok(0) => true,
            // The next request is there already.
            Ok(_) => false,
            Err(e) => e.kind() != io::ErrorKind::WouldBlock,
        }
    }
}

pub struct Reply {
    pub status: u16,
    pub kind: Cow<'static, str>,
    /// For the header Cache-Control.
    pub keep: &'static str,
    /// The body is packed with gzip, which every browser unpacks.
    pub packed: bool,
    pub body: Cow<'static, [u8]>,
    /// The key for a client whose connection becomes a WebSocket, and who takes it over.
    pub socket: Option<(String, Host)>,
}

/// Who takes over the connection of a WebSocket.
pub type Host = fn(BufReader<TcpStream>);

impl Reply {
    pub fn new(status: u16, kind: impl Into<Cow<'static, str>>, body: impl Into<Cow<'static, [u8]>>) -> Reply {
        Reply { status, kind: kind.into(), keep: "no-store", packed: false, body: body.into(), socket: None }
    }

    pub fn text(status: u16, t: &'static str) -> Reply {
        Reply::new(status, "text/plain; charset=utf-8", t.as_bytes())
    }

    /// Makes a WebSocket of the connection of a request that asks for one, and hands it over.
    pub fn socket(r: &Request, to: fn(BufReader<TcpStream>)) -> Reply {
        let is = |k: &str, v: &str| r.header(k).is_some_and(|h| h.split(',').any(|x| x.trim().eq_ignore_ascii_case(v)));
        let key = r.header("Sec-WebSocket-Key").filter(|_| is("Upgrade", "websocket") && is("Connection", "upgrade") && is("Sec-WebSocket-Version", "13"));
        match key {
            Some(k) if r.left == 0 && !r.old => Reply { socket: Some((crate::socket::accept(k), to)), ..Reply::text(101, "") },
            _ => Reply::text(400, "this is not how a WebSocket is opened"),
        }
    }
}

/// Answers whoever comes, for ever.
pub fn listen(at: TcpListener, answer: impl Fn(&mut Request) -> Reply + Send + Sync + Copy + 'static) {
    static OPEN: AtomicUsize = AtomicUsize::new(0);
    /// Counts the connection for as long as it is there, however its thread ends.
    struct Seat;
    impl Drop for Seat {
        fn drop(&mut self) {
            OPEN.fetch_sub(1, Ordering::Relaxed);
        }
    }
    for s in at.incoming() {
        let Ok(s) = s else {
            // Too many open files, or a client that has gone already. The next one may do better in a moment.
            std::thread::sleep(std::time::Duration::from_millis(20));
            continue;
        };
        OPEN.fetch_add(1, Ordering::Relaxed);
        let seat = Seat;
        if OPEN.load(Ordering::Relaxed) > MOST {
            // Room comes back when others have been idle for long enough.
            let mut s = s;
            let _ = s.set_write_timeout(Some(Duration::from_millis(50)));
            let _ = send(&mut s, &Reply::text(503, "too many connections"), false, false);
            continue;
        }
        let run = move || {
            let _seat = seat;
            // Errors here are those of a client that has gone.
            let _ = talk(s, answer);
            // What the thread leaves behind goes back to the system with it.
            mimalloc::collect(true);
        };
        // Without another thread the client is turned away, and the others go on.
        let _ = std::thread::Builder::new().name("connection".into()).spawn(run);
    }
}

/// One request after the other, until one side has enough.
fn talk(s: TcpStream, answer: impl Fn(&mut Request) -> Reply) -> io::Result<()> {
    // Answers are written in one piece; nothing is won by waiting for more.
    s.set_nodelay(true)?;
    s.set_write_timeout(Some(STILL))?;
    let mut from = BufReader::new(s);
    // Whether there was an answer since memory was given back.
    let mut used = false;
    loop {
        if std::mem::take(&mut used) {
            from.get_ref().set_read_timeout(Some(REST))?;
            match from.fill_buf() {
                // Nothing has come yet. Windows has another word for that than the others.
                Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => mimalloc::collect(true),
                Err(e) => return Err(e),
                Ok(_) => {}
            }
        }
        // An idle connection may stay for longer than one in the middle of a request.
        from.get_ref().set_read_timeout(Some(IDLE))?;
        if from.fill_buf()?.is_empty() {
            return Ok(());
        }
        from.get_ref().set_read_timeout(Some(STILL))?;
        let mut r = match head(&mut from) {
            Ok(Some(r)) => r,
            Ok(None) => return Ok(()),
            Err(why) => {
                send(from.get_mut(), &why, false, false)?;
                // What made it no request may only be the beginning of what is sent.
                return drain(from);
            }
        };
        let says = |w: &str| r.header("Connection").is_some_and(|c| c.split(',').any(|c| c.trim().eq_ignore_ascii_case(w)));
        let mut go_on = if r.old { says("keep-alive") } else { !says("close") };
        let only_head = r.method == "HEAD";
        let reply = answer(&mut r);
        if let Some((key, to)) = reply.socket {
            let head = format!("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {key}\r\n\r\n");
            from.get_mut().write_all(head.as_bytes())?;
            to(from);
            return Ok(());
        }
        // A body that nobody has read is in the way of the next request.
        let rest = r.left;
        go_on &= rest == 0;
        send(from.get_mut(), &reply, only_head, go_on)?;
        used = true;
        if !go_on {
            // The client hears of the end at once, whoever else has a handle of the connection.
            return if rest > 0 { drain(from) } else { from.get_ref().shutdown(Shutdown::Write) };
        }
    }
}

/// Takes what the client still sends and throws it away. Closing at once would break the connection, and many clients
/// would report that in place of the answer.
fn drain(mut from: BufReader<TcpStream>) -> io::Result<()> {
    from.get_ref().shutdown(Shutdown::Write)?;
    // A sender that is held up for a moment is not done yet: once there was no room for more, macOS asks again only after five seconds.
    // One that has the answer closes, which ends this at once.
    from.get_ref().set_read_timeout(Some(Duration::from_secs(12)))?;
    let (t, mut b) = (Instant::now(), vec![0; 1 << 16]);
    while t.elapsed() < STILL && from.read(&mut b)? > 0 {}
    Ok(())
}

/// Reads up to the empty line; `None` if the client has gone, and the answer to give if this is no request.
fn head(from: &mut BufReader<TcpStream>) -> Result<Option<Request<'_>>, Reply> {
    let mut lines = Vec::new();
    let mut room = HEAD;
    loop {
        let mut l = Vec::new();
        match from.by_ref().take(room).read_until(b'\n', &mut l) {
            Ok(0) if room > 0 => return Ok(None),
            Err(_) => return Ok(None),
            Ok(n) => room -= n as u64,
        }
        if !l.ends_with(b"\n") {
            return if room == 0 { Err(Reply::text(431, "the head of the request is too long")) } else { Ok(None) };
        }
        let l = String::from_utf8_lossy(&l).trim_end_matches(['\r', '\n']).to_string();
        match l.is_empty() {
            // Some clients end the request before with one line too many.
            true if lines.is_empty() => {}
            true => break,
            false => lines.push(l),
        }
    }
    let bad = || Reply::text(400, "this is not a request");
    let mut first = lines[0].split(' ');
    let (Some(method), Some(target), Some(kind @ ("HTTP/1.1" | "HTTP/1.0")), None) = (first.next(), first.next(), first.next(), first.next()) else {
        return Err(bad());
    };
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let headers: Vec<(String, String)> =
        lines[1..].iter().map(|l| l.split_once(':').map(|(k, v)| (k.to_string(), v.trim().to_string()))).collect::<Option<_>>().ok_or_else(bad)?;
    let get = |k: &str| headers.iter().find(|h| h.0.eq_ignore_ascii_case(k)).map(|h| h.1.as_str());
    if get("Transfer-Encoding").is_some() {
        return Err(Reply::text(411, "the request needs a Content-Length"));
    }
    // One length, in plain digits.
    let mut left = None;
    for (_, v) in headers.iter().filter(|h| h.0.eq_ignore_ascii_case("Content-Length")) {
        let n: u64 = Some(v).filter(|v| v.bytes().all(|b| b.is_ascii_digit())).and_then(|v| v.parse().ok()).ok_or_else(bad)?;
        if left.replace(n).is_some_and(|m| m != n) {
            return Err(bad());
        }
    }
    let left = left.unwrap_or(0);
    let asks = get("Expect").is_some_and(|e| e.eq_ignore_ascii_case("100-continue"));
    Ok(Some(Request { method: method.into(), path: path.into(), query: query.into(), old: kind == "HTTP/1.0", headers, left, from, asks }))
}

fn send(to: &mut TcpStream, r: &Reply, only_head: bool, go_on: bool) -> io::Result<()> {
    let word = match r.status {
        200 => "OK",
        202 => "Accepted",
        204 => "No Content",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        411 => "Length Required",
        413 => "Content Too Large",
        431 => "Request Header Fields Too Large",
        503 => "Service Unavailable",
        _ => "Internal Server Error",
    };
    let mut b = format!("HTTP/1.1 {} {word}\r\n", r.status);
    // No page from elsewhere may show this one in a frame or read its files.
    b += "X-Frame-Options: DENY\r\nContent-Security-Policy: frame-ancestors 'none'\r\nCross-Origin-Resource-Policy: same-origin\r\n";
    // An answer without content has neither a length nor a kind.
    if r.status != 204 {
        b += &format!("Content-Length: {}\r\nContent-Type: {}\r\nCache-Control: {}\r\nX-Content-Type-Options: nosniff\r\n", r.body.len(), r.kind, r.keep);
        if r.packed {
            b += "Content-Encoding: gzip\r\n";
        }
    }
    b += if go_on { "\r\n" } else { "Connection: close\r\n\r\n" };
    let mut b = b.into_bytes();
    if !only_head && r.status != 204 {
        b.extend_from_slice(&r.body);
    }
    to.write_all(&b)
}
