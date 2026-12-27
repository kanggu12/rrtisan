//! Planners from outside: any program that reads a request on its standard input and prints a path.
//!
//! The request is one line of JSON with the map in the format of its file, the seed, and what ends the search:
//! `{"map": …, "seed": 1, "samples": 5000, "time_ms": null, "stop_at_goal": true}`. The answer is
//! `{"path": [[x, y], …]}`, with a height on maps that have one and the time as the last of four numbers where obstacles
//! move. An empty path says that none was found. `"ms"` may tell how long the search itself took; without it the whole
//! life of the program counts. `"samples"`, `"nodes"`, `"checks"` and `"gains"` may tell what else is known of it.

use rrtisan_engine::api::points;
use rrtisan_engine::map::scene::Scene;
use rrtisan_engine::map::world::World;
use rrtisan_engine::planner::{Effort, Gain, Run, Settings, Values, adopt, info, turn_of};
use serde::Deserialize;
use std::io::{Read, Write};
use std::process::{Child, Command, Stdio};
use std::str::FromStr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};

/// The longest answer: a path of a million corners has about this size.
const MOST: u64 = 64 << 20;

/// After this time without an answer the one who waits is told for what.
const PATIENCE: Duration = Duration::from_secs(10);

/// What a planner prints. Names that are not known are its own business.
#[derive(Deserialize)]
struct Answer {
    path: Vec<Vec<f64>>,
    ms: Option<f64>,
    #[serde(default)]
    samples: usize,
    #[serde(default)]
    nodes: usize,
    #[serde(default)]
    checks: u64,
    #[serde(default)]
    gains: Vec<Gain>,
}

impl Answer {
    fn read(b: &[u8]) -> Result<Answer, String> {
        serde_json::from_slice(b).map_err(|e| {
            let said = String::from_utf8_lossy(b);
            match said.trim() {
                "" => "it printed no answer".into(),
                // Mostly it is a message that was meant for the standard error. Its beginning tells which one.
                s if !e.is_data() => format!("the answer is not JSON: \"{}\"", s.chars().take(80).collect::<String>().lines().next().unwrap_or("")),
                _ => format!("the answer cannot be used: {e}"),
            }
        })
    }
}

#[derive(Clone, Debug)]
pub struct Plug {
    pub name: String,
    command: String,
    /// Whether that has been said: once is enough.
    slow: Arc<AtomicBool>,
}

/// The groups of the programs that run, each called by the number of its first process.
#[cfg(unix)]
static GROUPS: std::sync::Mutex<Vec<i32>> = std::sync::Mutex::new(Vec::new());

/// Programs in groups of their own do not hear the Ctrl+C that ends this one, so it is passed on.
#[cfg(unix)]
pub fn guard() {
    let _ = ctrlc::set_handler(|| {
        if let Ok(all) = GROUPS.lock() {
            all.iter().for_each(|&g| kill(g));
        }
        std::process::exit(130)
    });
}
/// On Windows all programs of a window get it.
#[cfg(not(unix))]
pub fn guard() {}

#[cfg(unix)]
fn kill(group: i32) {
    let _ = nix::sys::signal::killpg(nix::unistd::Pid::from_raw(group), nix::sys::signal::Signal::SIGKILL);
}

/// A program that was started, with all that it starts itself. The shell in between is not the one that plans.
struct Started(Child);

impl Started {
    fn new(c: &mut Command) -> std::io::Result<Started> {
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(c, 0);
        let child = c.spawn()?;
        #[cfg(unix)]
        if let Ok(mut all) = GROUPS.lock() {
            all.push(child.id() as i32);
        }
        Ok(Started(child))
    }
}

impl Drop for Started {
    fn drop(&mut self) {
        // Also after a good answer: what it has left running would spoil the times of the others.
        #[cfg(unix)]
        {
            kill(self.0.id() as i32);
            if let Ok(mut all) = GROUPS.lock() {
                all.retain(|&g| g != self.0.id() as i32);
            }
        }
        #[cfg(windows)]
        if let Ok(None) = self.0.try_wait() {
            let _ = Command::new("taskkill").args(["/T", "/F", "/PID", &self.0.id().to_string()]).stdout(Stdio::null()).stderr(Stdio::null()).status();
        }
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl FromStr for Plug {
    type Err = String;
    fn from_str(s: &str) -> Result<Plug, String> {
        match s.split_once('=') {
            Some((n, _)) if info(n.trim()).is_some() => Err(format!("\"{}\" is the name of a planner that is built in", n.trim())),
            Some((n, c)) if !n.trim().is_empty() && !c.trim().is_empty() => Ok(Plug { name: n.trim().into(), command: c.trim().into(), slow: Arc::default() }),
            _ => Err("a planner of your own is given as name=command".into()),
        }
    }
}

impl Plug {
    /// What the record of a run says of its settings: those that the planner was told, and what is done with its path.
    fn told(&self, set: &Settings) -> Settings {
        let Settings { seed, samples, time_ms, stop_at_goal, post, post_mode, epsilon, turn, turn_radius, turn_accel, .. } = set.clone();
        Settings {
            planner: self.name.clone(),
            seed,
            samples,
            time_ms,
            stop_at_goal,
            post,
            post_mode,
            epsilon,
            turn,
            turn_radius,
            turn_accel,
            ..Default::default()
        }
    }

    /// The run of a seed that went wrong: without a path, and with the reason.
    pub fn failed(&self, s: &Scene, w: &World, set: &Settings, why: String) -> Result<Run, String> {
        let mut none = adopt(s, w, Vec::new(), self.told(set), Effort::default(), &|| 0.0, &|_, _| true)?;
        // It took no time that would say anything about the planner.
        none.counts.plan_ms = f64::NAN;
        Ok(Run { note: why, ..none })
    }

    pub fn run(&self, s: &Scene, w: &World, set: &Settings) -> Result<Run, String> {
        let fault = |e: String| format!("{}: {e}", self.name);
        // Its corners are measured as the arcs that the vehicle flies there, if it needs any.
        let turn = turn_of(w, set, &Values::of(w, set).map_err(fault)?);
        let ask =
            serde_json::json!({ "map": s, "seed": set.seed, "samples": set.samples, "time_ms": set.time_ms, "stop_at_goal": set.stop_at_goal, "turn": turn })
                .to_string();
        // The shell takes quotes and paths as the user is used to.
        let (shell, flag) = if cfg!(windows) { ("cmd", "/C") } else { ("sh", "-c") };
        let t = Instant::now();
        let mut shell = Command::new(shell);
        shell.arg(flag);
        // cmd reads the line as it is; quotes that Rust would escape are unknown to it.
        #[cfg(windows)]
        std::os::windows::process::CommandExt::raw_arg(&mut shell, &self.command);
        #[cfg(not(windows))]
        shell.arg(&self.command);
        let mut started = Started::new(shell.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped())).map_err(|e| fault(e.to_string()))?;
        let child = &mut started.0;
        let mut input = child.stdin.take().ok_or_else(|| fault("no standard input".into()))?;
        // A program may answer before it has read everything, and a full pipe in both directions would block.
        std::thread::spawn(move || {
            let _ = input.write_all(ask.as_bytes()).and_then(|_| input.write_all(b"\n"));
        });
        // What it says is read beside this thread, which has to look at the clock.
        let (give, take) = channel();
        let read = |from: Option<Box<dyn Read + Send>>, first: bool| {
            let give = give.clone();
            std::thread::spawn(move || {
                let mut b = Vec::new();
                let _ = from.map(|f| f.take(MOST + 1).read_to_end(&mut b));
                let _ = give.send((first, b));
            });
        };
        read(child.stdout.take().map(|o| Box::new(o) as _), true);
        read(child.stderr.take().map(|o| Box::new(o) as _), false);
        // A limit of time is a wish to the program. One that takes much longer hangs.
        let end = set.time_ms.map(|m| t + Duration::from_secs_f64((m * 3e-3).min(1e6) + 10.0));
        let left = || end.map_or(Duration::MAX, |e| e.saturating_duration_since(Instant::now()));
        let (mut out, mut said) = (None, None);
        let fine = loop {
            if out.as_ref().is_some_and(|b: &Vec<u8>| b.len() as u64 > MOST) {
                break Err("the answer is too long".to_string());
            }
            if out.is_some() && said.is_some() {
                match child.try_wait() {
                    Ok(Some(status)) => break Ok(status),
                    Err(e) => break Err(e.to_string()),
                    // It has closed both and does something else yet.
                    Ok(None) if left() > Duration::ZERO => std::thread::sleep(Duration::from_millis(1)),
                    Ok(None) => break Err("no end long after the limit of time".into()),
                }
                continue;
            }
            // Without a limit it may take as long as it likes, but not without a word.
            if end.is_none() && t.elapsed() >= PATIENCE && !self.slow.swap(true, Ordering::Relaxed) {
                eprintln!("rrtisan: {}: no answer to seed {} after {} s yet; --time-ms sets a limit", self.name, set.seed, PATIENCE.as_secs());
            }
            match take.recv_timeout(left().min(PATIENCE)) {
                Ok((true, b)) => out = Some(b),
                Ok((false, b)) => said = Some(b),
                Err(RecvTimeoutError::Timeout) if left() > Duration::ZERO => {}
                Err(_) => break Err("no answer long after the limit of time".into()),
            }
        };
        let life = t.elapsed().as_secs_f64() * 1e3;
        let status = fine.map_err(fault)?;
        drop(started);
        if !status.success() {
            let said = said.unwrap_or_default();
            return Err(fault(format!("ended with {status}: {}", String::from_utf8_lossy(&said).trim().lines().last().unwrap_or(""))));
        }
        let a = Answer::read(&out.unwrap_or_default()).map_err(fault)?;
        let by = Effort { ms: a.ms.unwrap_or(life), samples: a.samples, nodes: a.nodes, checks: a.checks, gains: a.gains };
        let t = Instant::now();
        adopt(s, w, points(s, &a.path).map_err(fault)?, self.told(set), by, &|| t.elapsed().as_secs_f64() * 1e3, &|_, _| true).map_err(fault)
    }
}
