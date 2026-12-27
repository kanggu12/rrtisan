//! WebSockets, as far as the pages of this program need them: whole messages of text in both directions (RFC 6455).
//!
//! A page has one of these open for as long as it is there. A request that waits would do as well, but a browser has only six
//! connections of that kind for a server, and all tabs share them.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// How long nothing may come before the other side is asked whether it is still there. If nothing comes after that either, it
/// is not.
const QUIET: Duration = Duration::from_secs(40);
/// How long a message that has begun may stand still.
const STILL: Duration = Duration::from_secs(20);

/// The kinds of frames.
const MORE: u8 = 0;
const TEXT: u8 = 1;
const BYTES: u8 = 2;
const CLOSE: u8 = 8;
const PING: u8 = 9;
const PONG: u8 = 10;

/// What the server answers to the key of the client, so that both know that they speak of the same thing.
pub fn accept(key: &str) -> String {
    crate::base64::write(&sha1(format!("{key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11").as_bytes()))
}

/// The end at which one writes. Several threads may have it.
#[derive(Clone)]
pub struct Writer(Arc<Mutex<TcpStream>>);

impl Writer {
    pub fn text(&self, s: &str) -> io::Result<()> {
        self.frame(TEXT, s.as_bytes())
    }

    /// A frame of the server is one piece and not masked.
    fn frame(&self, kind: u8, b: &[u8]) -> io::Result<()> {
        let mut f = vec![0x80 | kind];
        match b.len() {
            n if n < 126 => f.push(n as u8),
            n if n < 1 << 16 => {
                f.push(126);
                f.extend((n as u16).to_be_bytes());
            }
            n => {
                f.push(127);
                f.extend((n as u64).to_be_bytes());
            }
        }
        f.extend(b);
        self.0.lock().unwrap_or_else(|e| e.into_inner()).write_all(&f)
    }
}

/// The end at which one reads.
pub struct Reader {
    from: BufReader<TcpStream>,
    to: Writer,
}

/// Both ends of a connection that has just become a WebSocket.
pub fn open(from: BufReader<TcpStream>) -> io::Result<(Reader, Writer)> {
    let to = Writer(Arc::new(Mutex::new(from.get_ref().try_clone()?)));
    Ok((Reader { from, to: to.clone() }, to))
}

impl Reader {
    /// The next message of at most `most` bytes, or nothing once the other side has closed.
    pub fn next(&mut self, most: usize) -> io::Result<Option<Vec<u8>>> {
        let bad = |why: &str| io::Error::new(io::ErrorKind::InvalidData, why.to_string());
        let mut whole: Option<Vec<u8>> = None;
        loop {
            self.wait()?;
            let mut two = [0; 2];
            self.from.read_exact(&mut two)?;
            let (last, kind) = (two[0] & 0x80 != 0, two[0] & 0x0f);
            // Nothing was agreed on for which the three bits behind the first one could stand, and every client masks.
            if two[0] & 0x70 != 0 || two[1] & 0x80 == 0 {
                return Err(bad("not a frame of a client"));
            }
            let n = match two[1] & 0x7f {
                126 => {
                    let mut b = [0; 2];
                    self.from.read_exact(&mut b)?;
                    u16::from_be_bytes(b) as u64
                }
                127 => {
                    let mut b = [0; 8];
                    self.from.read_exact(&mut b)?;
                    u64::from_be_bytes(b)
                }
                n => n as u64,
            };
            // What only keeps the connection comes in one short piece.
            if kind >= CLOSE && (!last || n > 125) {
                return Err(bad("a frame that is too long for its kind"));
            }
            let had = whole.as_ref().map_or(0, Vec::len) as u64;
            if n.saturating_add(had) > most as u64 {
                return Err(bad("the message is too large"));
            }
            let mut mask = [0; 4];
            self.from.read_exact(&mut mask)?;
            let mut b = vec![0; n as usize];
            self.from.read_exact(&mut b)?;
            b.iter_mut().zip(mask.iter().cycle()).for_each(|(x, m)| *x ^= m);
            match (kind, &mut whole) {
                // These may stand between the pieces of a message.
                (PING, _) => self.to.frame(PONG, &b)?,
                (PONG, _) => {}
                (CLOSE, _) => {
                    let _ = self.to.frame(CLOSE, b.get(..2).unwrap_or_default());
                    return Ok(None);
                }
                (TEXT | BYTES, None) => whole = Some(b),
                (MORE, Some(w)) => w.append(&mut b),
                _ => return Err(bad("a frame out of order")),
            }
            if last
                && kind < CLOSE
                && let Some(w) = whole.take()
            {
                return Ok(Some(w));
            }
        }
    }

    /// Waits for the next frame. Whoever is quiet for long is asked once whether they are there: a computer that was shut says
    /// nothing at all.
    fn wait(&mut self) -> io::Result<()> {
        self.from.get_ref().set_read_timeout(Some(QUIET))?;
        for asked in [false, true] {
            match self.from.fill_buf() {
                Ok([]) => return Err(io::ErrorKind::UnexpectedEof.into()),
                Ok(_) => break,
                Err(e) if !asked && matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => self.to.frame(PING, &[])?,
                Err(e) => return Err(e),
            }
        }
        self.from.get_ref().set_read_timeout(Some(STILL))
    }
}

/// SHA-1, which the opening of a WebSocket asks for. Nothing here is kept safe by it.
fn sha1(b: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x6745_2301, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476, 0xc3d2_e1f0];
    // A one, zeros up to the last eight bytes of a block, and there the length in bits.
    let mut all = b.to_vec();
    all.push(0x80);
    all.resize(all.len() + (120 - all.len() % 64) % 64, 0);
    all.extend((b.len() as u64 * 8).to_be_bytes());
    for block in all.as_chunks::<64>().0 {
        let mut w = [0u32; 80];
        for (i, x) in block.as_chunks::<4>().0.iter().enumerate() {
            w[i] = u32::from_be_bytes(*x);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, w) in w.iter().enumerate() {
            let (f, k) = match i / 20 {
                0 => ((b & c) | (!b & d), 0x5a82_7999),
                1 => (b ^ c ^ d, 0x6ed9_eba1),
                2 => ((b & c) | (b & d) | (c & d), 0x8f1b_bcdc),
                _ => (b ^ c ^ d, 0xca62_c1d6u32),
            };
            let t = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(*w);
            (e, d, c, b, a) = (d, c, b.rotate_left(30), a, t);
        }
        for (h, x) in h.iter_mut().zip([a, b, c, d, e]) {
            *h = h.wrapping_add(x);
        }
    }
    let mut out = [0; 20];
    for (o, h) in out.as_chunks_mut::<4>().0.iter_mut().zip(h) {
        *o = h.to_be_bytes();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn hashes_are_those_of_the_standard() {
        let hex = |b: &[u8]| sha1(b).iter().map(|x| format!("{x:02x}")).collect::<String>();
        assert_eq!(hex(b"abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
        assert_eq!(hex(b""), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
        // Lengths around that of a block, where the padding needs one more.
        assert_eq!(hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"), "84983e441c3bd26ebaae4aa1f95129e5e54670f1");
        assert_eq!(hex(&[b'a'; 64]), "0098ba824b5c16427bd7a1122a5a442a25ec644d");
        // The example of the protocol.
        assert_eq!(accept("dGhlIHNhbXBsZSBub25jZQ=="), "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
    }

    /// Two ends of a connection on this machine.
    fn pair() -> (TcpStream, TcpStream) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let a = TcpStream::connect(l.local_addr().unwrap()).unwrap();
        (a, l.accept().unwrap().0)
    }

    /// A frame as a browser sends it.
    fn frame(first: u8, b: &[u8]) -> Vec<u8> {
        let mask = [7, 1, 250, 33];
        let mut f = vec![first];
        match b.len() {
            n if n < 126 => f.push(0x80 | n as u8),
            n if n < 1 << 16 => {
                f.push(0x80 | 126);
                f.extend((n as u16).to_be_bytes());
            }
            n => {
                f.push(0x80 | 127);
                f.extend((n as u64).to_be_bytes());
            }
        }
        f.extend(mask);
        f.extend(b.iter().zip(mask.iter().cycle()).map(|(x, m)| x ^ m));
        f
    }

    #[test]
    fn messages_of_every_length_and_in_pieces_arrive() {
        let (mut page, here) = pair();
        let (mut r, w) = open(BufReader::new(here)).unwrap();
        let long = vec![b'x'; 70_000];
        let send = {
            let long = long.clone();
            std::thread::spawn(move || {
                page.write_all(&frame(0x80 | TEXT, b"one")).unwrap();
                // A question between the two pieces of a message.
                page.write_all(&[frame(TEXT, b"two "), frame(0x80 | PING, b"?"), frame(0x80 | MORE, &[b'y'; 300])].concat()).unwrap();
                page.write_all(&frame(0x80 | BYTES, &long)).unwrap();
                page.write_all(&frame(0x80 | CLOSE, &1000u16.to_be_bytes())).unwrap();
                let mut all = Vec::new();
                page.read_to_end(&mut all).unwrap();
                all
            })
        };
        assert_eq!(r.next(1 << 20).unwrap().as_deref(), Some(&b"one"[..]));
        assert_eq!(r.next(1 << 20).unwrap().map(|b| (b.len(), b[4])), Some((304, b'y')));
        w.text(&"z".repeat(200)).unwrap();
        assert_eq!(r.next(1 << 20).unwrap(), Some(long));
        assert_eq!(r.next(1 << 20).unwrap(), None);
        drop((r, w));
        // The answer to the question, the text with its length in two more bytes, and the word that it is over.
        let all = send.join().unwrap();
        assert_eq!(all[..3], [0x80 | PONG, 1, b'?']);
        assert_eq!(all[3..8], [0x80 | TEXT, 126, 0, 200, b'z']);
        assert_eq!(all[207..], [0x80 | CLOSE, 2, 3, 232]);
    }

    #[test]
    fn what_is_too_large_or_no_frame_ends_it() {
        for bad in [frame(0x80 | TEXT, &[0; 500]), vec![0x80 | TEXT, 2, b'h', b'i'], frame(0xc0 | TEXT, b"hi"), frame(0x80 | MORE, b"hi")] {
            let (mut page, here) = pair();
            page.write_all(&bad).unwrap();
            assert!(open(BufReader::new(here)).unwrap().0.next(400).is_err());
        }
    }
}
