//! Results in the format of the benchmark logs of OMPL, for `ompl_benchmark_statistics.py` and Planner Arena.
//!
//! The format is described at <https://ompl.kavrakilab.org/benchmark.html>. Times are in seconds there, and a value
//! that a run does not have is left empty.

use crate::planner::{Gain, Run};
use serde::Deserialize;
use std::fmt::Write;

/// What a log says about one run.
#[derive(Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct Line {
    pub ok: bool,
    pub cost: Option<f64>,
    pub length: f64,
    pub clearance: Option<f64>,
    pub plan_ms: f64,
    pub post_ms: f64,
    pub first_ms: Option<f64>,
    pub samples: usize,
    pub nodes: usize,
    pub checks: u64,
    /// Lines of the path.
    pub segments: usize,
    pub gains: Vec<Gain>,
}

impl From<&Run> for Line {
    fn from(r: &Run) -> Line {
        let (c, v) = (&r.counts, &r.verdict);
        Line {
            ok: v.ok,
            // A path that failed the check is no solution, and its cost would mix with those of the others.
            cost: r.cost.filter(|_| v.ok),
            length: v.length,
            clearance: v.clearance,
            plan_ms: c.plan_ms,
            post_ms: c.post_ms,
            first_ms: c.first_ms,
            samples: c.samples,
            nodes: c.nodes,
            checks: c.checks,
            segments: r.path.len().saturating_sub(1),
            gains: if v.ok { r.gains.clone() } else { Vec::new() },
        }
    }
}

#[derive(Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct Log {
    /// Name of the experiment, usually that of the map.
    pub name: String,
    /// When it began, as `2026-12-25 14:03:00`; the engine has no calendar.
    pub date: String,
    /// First seed, and the greatest number of samples of a run.
    pub seed: u64,
    pub samples: usize,
    /// What the map was, in any words.
    #[serde(default)]
    pub setup: String,
    pub planners: Vec<(String, Vec<Line>)>,
}

/// The states a run can end in, in the order in which OMPL numbers them.
const STATUS: &str = "Unknown status|Invalid start|Invalid goal|Unrecognized goal type|Timeout|Approximate solution|Exact solution|Crash|Abort|Infeasible";

pub fn log(l: &Log) -> String {
    // Names go into lines of their own, and a line break in one would end it.
    let line = |s: &str| s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>();
    let mut s = String::new();
    let all: f64 = l.planners.iter().flat_map(|p| &p.1).map(|r| r.plan_ms + r.post_ms).sum();
    let most = l.planners.iter().flat_map(|p| &p.1).map(|r| r.plan_ms + r.post_ms).fold(0.0, f64::max);
    let runs = l.planners.iter().map(|p| p.1.len()).max().unwrap_or(0);
    // Whose machine it was is nobody's business.
    let _ = write!(
        s,
        "rrtisan version {}\nExperiment {}\n0 experiment properties\nRunning on UNKNOWN\nStarting at {}\n",
        env!("CARGO_PKG_VERSION"),
        line(&l.name),
        line(&l.date)
    );
    let _ = write!(s, "<<<|\n{}\nAt most {} samples per run\n|>>>\n<<<|\n\n|>>>\n", line(&l.setup), l.samples);
    // There is no limit of time or memory: the longest run stands for the first.
    let _ = write!(
        s,
        "{} is the random seed\n{} seconds per run\n0 MB per run\n{runs} runs per planner\n{} seconds spent to collect the data\n",
        l.seed,
        most / 1e3,
        all / 1e3
    );
    let _ = write!(s, "1 enum type\nstatus|{STATUS}\n{} planners\n", l.planners.len());
    let o = |x: Option<f64>| x.map_or(String::new(), |x| x.to_string());
    for (name, runs) in &l.planners {
        let _ = write!(
            s,
            "{}\n0 common properties\n14 properties for each run\nbest cost REAL\ncollision checks INTEGER\ncorrect solution BOOLEAN\ngraph states INTEGER\niterations INTEGER\nmemory REAL\nsimplification time REAL\nsolution clearance REAL\nsolution length REAL\nsolution segments INTEGER\nsolved BOOLEAN\nstatus ENUM\ntime REAL\ntime to first solution REAL\n{} runs\n",
            line(name),
            runs.len()
        );
        for r in runs {
            let has = r.cost.is_some();
            let of = |x: f64| if has { x.to_string() } else { String::new() };
            let v = [
                o(r.cost),
                r.checks.to_string(),
                if has { (r.ok as u8).to_string() } else { String::new() },
                r.nodes.to_string(),
                r.samples.to_string(),
                String::new(),
                (r.post_ms / 1e3).to_string(),
                if has { o(r.clearance) } else { String::new() },
                of(r.length),
                of(r.segments as f64),
                (r.ok as u8).to_string(),
                if r.ok { 6 } else { 4 }.to_string(),
                (r.plan_ms / 1e3).to_string(),
                o(r.first_ms.map(|t| t / 1e3)),
            ];
            let _ = writeln!(s, "{}; ", v.join("; "));
        }
        let _ = write!(s, "3 progress properties for each run\ntime REAL\niterations INTEGER\nbest cost REAL\n{} runs\n", runs.len());
        for r in runs {
            for g in &r.gains {
                let _ = write!(s, "{},{},{},;", g.ms / 1e3, g.samples, g.cost);
            }
            s.push('\n');
        }
        s.push_str(".\n");
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_log_has_as_many_values_as_it_names() {
        let one = |cost| Line {
            ok: cost > 0.0,
            cost: (cost > 0.0).then_some(cost),
            length: cost,
            clearance: None,
            plan_ms: 2.0,
            post_ms: 0.0,
            first_ms: None,
            samples: 9,
            nodes: 3,
            checks: 4,
            segments: 2,
            gains: vec![Gain { samples: 1, ms: 0.5, cost: 7.0 }],
        };
        let t = log(&Log {
            name: "two\nlines".into(),
            date: "2026-12-25 12:00:00".into(),
            seed: 1,
            samples: 10,
            setup: String::new(),
            planners: vec![("RRT".into(), vec![one(5.0), one(0.0)])],
        });
        assert!(t.contains("Experiment two lines\n"));
        let l: Vec<&str> = t.lines().collect();
        let at = l.iter().position(|x| x.ends_with("properties for each run")).unwrap();
        let n: usize = l[at].split(' ').next().unwrap().parse().unwrap();
        assert_eq!(l[at + n + 1], "2 runs");
        assert_eq!(l[at + n + 2].matches(';').count(), n);
        assert_eq!(l[at + n + 3].matches(';').count(), n);
        assert_eq!(l.last(), Some(&"."));
    }
}
