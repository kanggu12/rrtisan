//! The side of the program: starts the helper, gives it the map, and takes its answers.
//!
//! A driver can fail, and it can hang. So nothing here waits for an answer without a limit, and after an error the helper is given up.

use crate::wire::*;
use std::io::{self, BufReader, BufWriter, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// How the helper is started. Without one there is no card.
pub enum Helper {
    /// This program itself, with such an argument: it then calls [`work`](crate::work).
    Myself(&'static str),
    /// Another program.
    Program(String),
    /// A program that lies in this one. It never touches the disk.
    Inside(&'static [u8]),
}

static HELPER: OnceLock<Helper> = OnceLock::new();

/// Tells how to start the helper. The first word counts.
pub fn helper(h: Helper) {
    let _ = HELPER.set(h);
}

/// So long may the driver take to find the card, and to make itself ready: the first time it translates the code for it.
const FIND: Duration = Duration::from_secs(10);
const BEGIN: Duration = Duration::from_secs(20);

/// A map is there in milliseconds, and a round ends when its time does. What takes this much longer has hung.
const LATE: Duration = Duration::from_secs(1);

/// How often a round is asked whether it is still wanted.
const LOOK: Duration = Duration::from_millis(5);

/// After an error the card is left alone for a while, and after each further one for twice as long.
const REST: Duration = Duration::from_secs(60);

/// A helper that has a card.
struct Card {
    /// Nothing only once it is given up.
    child: Option<Child>,
    to: BufWriter<ChildStdin>,
    answers: Receiver<Result<Answer, String>>,
    /// The number of the map that it holds.
    map: u64,
}

/// The helper of this program: one for all its runs, for a card does one thing after the other anyway.
struct Place {
    card: Option<Card>,
    /// A run has the card.
    lent: bool,
    /// Errors in a row, what the last one was, and until when the card is left alone.
    failed: u32,
    why: String,
    rest: Option<Instant>,
}

static PLACE: Mutex<Place> = Mutex::new(Place { card: None, lent: false, failed: 0, why: String::new(), rest: None });

/// The card, until the loan ends. Nothing if there is none, or if another run has it.
pub fn borrow() -> Option<Loan> {
    // Whoever holds the lock for long is starting the helper, for a run of its own.
    let mut p = PLACE.try_lock().ok()?;
    if p.lent || p.rests() {
        return None;
    }
    // One that nobody has asked for long has ended by itself. That is no error.
    if p.card.as_mut().is_some_and(|c| c.ended()) {
        p.card = None;
    }
    if p.card.is_none() {
        match HELPER.get().ok_or_else(none).and_then(|h| Card::start(h, FIND)).and_then(|(c, _)| c.ready(BEGIN)) {
            Ok(c) => p.card = Some(c),
            Err(e) => p.fail(e),
        }
    }
    let card = p.card.take()?;
    p.lent = true;
    Some(Loan(Some(card)))
}

/// The name of the card, or why none can be used.
pub fn look() -> Result<String, String> {
    // Cards do not come and go while a program runs. The helper that is asked ends at once.
    static NAME: OnceLock<Result<String, String>> = OnceLock::new();
    let name = NAME.get_or_init(|| HELPER.get().ok_or_else(none).and_then(|h| Card::start(h, FIND)).map(|(_, name)| name)).clone()?;
    match PLACE.try_lock() {
        Ok(p) if p.rests() => Err(format!("{name} has failed: {}", p.why)),
        _ => Ok(name),
    }
}

impl Place {
    fn rests(&self) -> bool {
        self.rest.is_some_and(|t| Instant::now() < t)
    }

    fn fail(&mut self, why: String) {
        self.rest = Some(Instant::now() + REST * (1 << self.failed.min(10)));
        self.failed += 1;
        self.why = why;
    }
}

/// The card while a run has it.
pub struct Loan(Option<Card>);

impl Loan {
    /// Brings the map with this number onto the card, which `map` gives if it is not there yet.
    pub fn hold(&mut self, id: u64, map: impl FnOnce() -> Map) -> Result<(), String> {
        self.ask(|c| c.hold(id, map))
    }

    /// One round on the map that the card holds. It ends early, without a path, when `go` says no.
    pub fn round(&mut self, ask: &Ask, go: &dyn Fn() -> bool) -> Result<Got, String> {
        self.ask(|c| c.round(ask, go))
    }

    /// Which of these lines are free, by the rule by which the lines of a graph are.
    pub fn free(&mut self, lines: Vec<[[f32; 4]; 2]>) -> Result<Vec<u32>, String> {
        self.ask(|c| c.free(lines))
    }

    /// After an error the card is gone.
    fn ask<T>(&mut self, f: impl FnOnce(&mut Card) -> Result<T, String>) -> Result<T, String> {
        let r = f(self.0.as_mut().ok_or("the graphics card has failed")?);
        if let Err(e) = &r {
            self.0 = None;
            if let Ok(mut p) = PLACE.lock() {
                p.fail(e.clone());
            }
        } else if let Ok(mut p) = PLACE.lock() {
            p.failed = 0;
        }
        r
    }
}

impl Drop for Loan {
    fn drop(&mut self) {
        if let Ok(mut p) = PLACE.lock() {
            (p.card, p.lent) = (self.0.take(), false);
        }
    }
}

impl Card {
    /// Starts a helper, which first says what the card is called.
    fn start(helper: &Helper, limit: Duration) -> Result<(Card, String), String> {
        let text = |e: io::Error| format!("the helper for the graphics card does not start: {e}");
        // Whatever holds the file of the helper has to live until it has started.
        let mut hold = None;
        let mut cmd = match helper {
            Helper::Myself(arg) => {
                let mut c = Command::new(std::env::current_exe().map_err(text)?);
                c.arg(arg);
                c
            }
            Helper::Program(p) => Command::new(p),
            Helper::Inside(b) => {
                let (f, path) = inside(b).map_err(text)?;
                hold = Some(f);
                Command::new(path)
            }
        };
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut cmd, 0x0800_0000); // no window of its own
        let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(text)?;
        drop(hold);
        let (Some(to), Some(from)) = (child.stdin.take(), child.stdout.take()) else { return Err("the helper has no pipes".into()) };
        let (say, answers) = channel();
        // Somebody else reads, so that whoever waits can stop waiting. This ends when the helper does.
        std::thread::spawn(move || {
            let mut from = BufReader::with_capacity(1 << 16, from);
            loop {
                let a = Answer::receive(&mut from).unwrap_or_else(|_| Err(gone()));
                let last = a.is_err();
                if say.send(a).is_err() || last {
                    return;
                }
            }
        });
        let mut c = Card { child: Some(child), to: BufWriter::with_capacity(1 << 16, to), answers, map: 0 };
        match c.wait(limit)? {
            Answer::Name(name) => Ok((c, name)),
            _ => Err(gone()),
        }
    }

    /// Waits until the helper has done all that comes before the first question.
    fn ready(mut self, limit: Duration) -> Result<Card, String> {
        self.wait(limit)?;
        Ok(self)
    }

    fn ended(&mut self) -> bool {
        self.child.as_mut().is_none_or(|c| !matches!(c.try_wait(), Ok(None)))
    }

    fn wait(&mut self, limit: Duration) -> Result<Answer, String> {
        self.answers.recv_timeout(limit).unwrap_or_else(|e| {
            Err(match e {
                RecvTimeoutError::Timeout => "the graphics card does not answer".into(),
                RecvTimeoutError::Disconnected => gone(),
            })
        })
    }

    fn send(&mut self, write: impl FnOnce(&mut BufWriter<ChildStdin>) -> io::Result<()>) -> Result<(), String> {
        write(&mut self.to).and_then(|()| self.to.flush()).map_err(|_| gone())
    }

    fn hold(&mut self, id: u64, map: impl FnOnce() -> Map) -> Result<(), String> {
        if self.map != id {
            self.send(|w| put(w, MAP).and_then(|()| map().send(w)))?;
            self.wait(FIND)?;
            self.map = id;
        }
        Ok(())
    }

    fn round(&mut self, ask: &Ask, go: &dyn Fn() -> bool) -> Result<Got, String> {
        self.send(|w| put(w, ROUND).and_then(|()| ask.send(w)))?;
        let mut end = Instant::now() + Duration::from_secs_f64(ask.left.clamp(0.0, 1e9) / 1e3) + LATE;
        let mut wanted = true;
        loop {
            match self.answers.recv_timeout(LOOK) {
                Ok(Ok(Answer::Got(g))) => return Ok(g),
                Ok(Err(e)) => return Err(e),
                Err(RecvTimeoutError::Timeout) if Instant::now() < end => {}
                Err(RecvTimeoutError::Timeout) => return Err("the graphics card does not answer".into()),
                _ => return Err(gone()),
            }
            if wanted && !go() {
                wanted = false;
                self.send(|w| put(w, STOP))?;
                end = Instant::now() + LATE;
            }
        }
    }

    fn free(&mut self, lines: Vec<[[f32; 4]; 2]>) -> Result<Vec<u32>, String> {
        self.send(|w| put(w, LINES).and_then(|()| put_all(w, &lines)))?;
        match self.wait(FIND)? {
            Answer::Free(x) => Ok(x),
            _ => Err(gone()),
        }
    }
}

impl Drop for Card {
    fn drop(&mut self) {
        let Some(mut child) = self.child.take() else { return };
        // It ends by itself when its input does, unless it hangs.
        let _ = child.kill();
        // One that hangs in the driver may outlive even that, and nobody has to wait for it.
        std::thread::spawn(move || child.wait());
    }
}

/// What an end of the pipe means.
fn gone() -> String {
    "the helper for the graphics card has ended".into()
}

fn none() -> String {
    "this build does not use graphics cards".into()
}

/// A file in memory with a program, and the path by which it can be started.
#[cfg(target_os = "linux")]
fn inside(b: &[u8]) -> io::Result<(std::fs::File, String)> {
    use std::os::fd::{AsRawFd, FromRawFd};
    unsafe extern "C" {
        fn memfd_create(name: *const std::ffi::c_char, flags: std::ffi::c_uint) -> std::ffi::c_int;
    }
    // 1: it is closed for programs that are started. 16: it can be a program itself, which kernels before 6.3 take for granted and refuse
    // to be told.
    // SAFETY: the name ends with a zero, and nobody else has the number of the new file.
    let made = [1 | 16, 1].iter().map(|&how| unsafe { memfd_create(c"rrtisan-gpu".as_ptr(), how) }).find(|&n| n >= 0);
    let mut f = unsafe { std::fs::File::from_raw_fd(made.ok_or_else(io::Error::last_os_error)?) };
    f.write_all(b)?;
    let path = format!("/proc/self/fd/{}", f.as_raw_fd());
    Ok((f, path))
}

#[cfg(not(target_os = "linux"))]
fn inside(_: &[u8]) -> io::Result<(std::fs::File, String)> {
    Err(io::Error::new(io::ErrorKind::Unsupported, "only on Linux"))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    /// Whatever the helper does, whoever waits for it hears of it in time.
    #[test]
    fn a_helper_that_fails_is_an_error_and_no_wait() {
        let soon = Duration::from_millis(200);
        let start = |p: &str| Card::start(&Helper::Program(p.into()), soon).err().unwrap();
        assert!(start("/nowhere/at/all").contains("does not start"));
        // One ends without a word, and one never says any.
        assert_eq!(start("true"), gone());
        let t = Instant::now();
        assert!(start("cat").contains("does not answer"));
        assert!(t.elapsed() < soon * 5);
    }

    #[test]
    fn a_card_that_failed_rests_longer_each_time() {
        let mut p = Place { card: None, lent: false, failed: 0, why: String::new(), rest: None };
        assert!(!p.rests());
        let mut last = Duration::ZERO;
        for _ in 0..40 {
            p.fail("broken".into());
            let rest = p.rest.unwrap() - Instant::now();
            assert!(p.rests() && rest + LATE >= last);
            last = rest;
        }
        assert!(last > REST * 1000);
    }
}
