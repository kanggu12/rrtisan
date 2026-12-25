//! Planners from outside: any program that reads a request on its standard input and prints a path.
//!
//! The request is one line of JSON, `{"map": …, "seed": 1, "samples": 5000, "time_ms": null}`, with the map in the
//! format of its file. The answer is `{"path": [[x, y], …]}`, with a height on maps that have one and the time as the
//! last of four numbers where obstacles move. An empty path says that none was found. `"ms"` may tell how long the
//! search itself took; without it the whole life of the program counts.

use rrtisan_engine::api::points;
use rrtisan_engine::planner::{Run, Settings, adopt};
use rrtisan_engine::scene::Scene;
use rrtisan_engine::world::World;
use serde_json::Value;
use std::io::Write;
use std::process::{Command, Stdio};
use std::str::FromStr;
use std::time::Instant;

#[derive(Clone, Debug)]
pub struct Plug {
    pub name: String,
    command: String,
}

impl FromStr for Plug {
    type Err = String;
    fn from_str(s: &str) -> Result<Plug, String> {
        match s.split_once('=') {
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
        let mut child = Command::new(shell)
            .arg(flag)
            .arg(&self.command)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| fault(e.to_string()))?;
        let mut input = child.stdin.take().ok_or_else(|| fault("no standard input".into()))?;
        // A program may answer before it has read everything, and a full pipe in both directions would block.
        let writer = std::thread::spawn(move || {
            let _ = input.write_all(ask.as_bytes()).and_then(|_| input.write_all(b"\n"));
        });
        let out = child.wait_with_output().map_err(|e| fault(e.to_string()))?;
        let life = t.elapsed().as_secs_f64() * 1e3;
        let _ = writer.join();
        if !out.status.success() {
            let said = String::from_utf8_lossy(&out.stderr);
            return Err(fault(format!("ended with {}: {}", out.status, said.trim().lines().last().unwrap_or(""))));
        }
        let a: Value = serde_json::from_slice(&out.stdout).map_err(|e| fault(format!("the answer is not JSON: {e}")))?;
        let path: Vec<Vec<f64>> = serde_json::from_value(a["path"].clone()).map_err(|e| fault(format!("the answer has no path: {e}")))?;
        adopt(s, w, points(&path).map_err(fault)?, &self.name, set.seed, a["ms"].as_f64().unwrap_or(life)).map_err(fault)
    }
}
