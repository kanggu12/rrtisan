//! Planners from outside: any program that reads a request on its standard input and prints a path.
//!
//! The request is one line of JSON with the map in the format of its file, the seed, and what ends the search:
//! `{"map": …, "seed": 1, "samples": 5000, "time_ms": null, "stop_at_goal": true}`. The answer is
//! `{"path": [[x, y], …]}`, with a height on maps that have one and the time as the last of four numbers where obstacles
//! move. An empty path says that none was found. `"ms"` may tell how long the search itself took; without it the whole
//! life of the program counts.

use rrtisan_engine::api::points;
use rrtisan_engine::planner::{Run, Settings, adopt, info};
use rrtisan_engine::scene::Scene;
use rrtisan_engine::world::World;
use serde_json::Value;
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::str::FromStr;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};

/// The longest answer: a path of a million corners has about this size.
const MOST: u64 = 64 << 20;

#[derive(Clone, Debug)]
pub struct Plug {
    pub name: String,
    command: String,
}

impl FromStr for Plug {
    type Err = String;
    fn from_str(s: &str) -> Result<Plug, String> {
        match s.split_once('=') {
            Some((n, _)) if info(n.trim()).is_some() => Err(format!("\"{}\" is the name of a planner that is built in", n.trim())),
            Some((n, c)) if !n.trim().is_empty() && !c.trim().is_empty() => Ok(Plug { name: n.trim().into(), command: c.trim().into() }),
            _ => Err("a planner of your own is given as name=command".into()),
        }
    }
}

impl Plug {
    pub fn run(&self, s: &Scene, w: &World, set: &Settings) -> Result<Run, String> {
        let fault = |e: String| format!("{}: {e}", self.name);
        let ask =
            serde_json::json!({ "map": s, "seed": set.seed, "samples": set.samples, "time_ms": set.time_ms, "stop_at_goal": set.stop_at_goal }).to_string();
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
        let mut child = shell.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| fault(e.to_string()))?;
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
            match take.recv_timeout(left().min(Duration::from_secs(3600))) {
                Ok((true, b)) => out = Some(b),
                Ok((false, b)) => said = Some(b),
                Err(RecvTimeoutError::Timeout) if left() > Duration::ZERO => {}
                Err(_) => break Err("no answer long after the limit of time".into()),
            }
        };
        let life = t.elapsed().as_secs_f64() * 1e3;
        let status = fine.map_err(|e| {
            let _ = child.kill();
            let _ = child.wait();
            fault(e)
        })?;
        if !status.success() {
            let said = said.unwrap_or_default();
            return Err(fault(format!("ended with {status}: {}", String::from_utf8_lossy(&said).trim().lines().last().unwrap_or(""))));
        }
        let a: Value = serde_json::from_slice(&out.unwrap_or_default()).map_err(|e| fault(format!("the answer is not JSON: {e}")))?;
        let path: Vec<Vec<f64>> = serde_json::from_value(a["path"].clone()).map_err(|e| fault(format!("the answer has no path: {e}")))?;
        let ms = match &a["ms"] {
            Value::Null => life,
            x => x.as_f64().filter(|&m| m >= 0.0).ok_or_else(|| fault(format!("ms is {x}, but must be a number from 0 on")))?,
        };
        adopt(s, w, points(s, &path).map_err(fault)?, &self.name, set.seed, ms).map_err(fault)
    }
}
