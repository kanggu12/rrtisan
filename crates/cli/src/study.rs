//! The experiments behind ApexRRT*, printed as tables, CSV or JSON.

use crate::{Tune, bytes, planner, read_map, say, seeds, told, with_margin};
use clap::{Args, Subcommand};
use rrtisan_engine::map::scene::{Pt, Scene};
use rrtisan_engine::record::table::{quantile, sorted};
use rrtisan_engine::study::{Study, study};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::time::Instant;

#[derive(Args)]
pub struct Lab {
    #[command(subcommand)]
    what: What,
}

#[derive(Subcommand)]
enum What {
    /// The law at every contact of the tight path: the speeds as seen from the obstacle, and the velocities along the edge
    Contacts {
        #[command(flatten)]
        all: Common,
    },
    /// First paths of many seeds, improved by shortcuts, by contraction and by contact rewiring, and the orders they end in
    Rules {
        #[command(flatten)]
        all: Common,
        /// First paths
        #[arg(short, long, default_value_t = 200)]
        runs: usize,
        /// Attempts of the random shortcuts on each path
        #[arg(long, default_value_t = 4000)]
        tries: usize,
    },
    /// What the proof has to do, for growing sets of obstacles
    Search {
        #[command(flatten)]
        all: Common,
        /// Names or numbers of the obstacles of one set, separated by commas; can be given several times. Without it the
        /// obstacles that the best path touches are added one by one
        #[arg(long)]
        only: Vec<String>,
        /// Search without the rule about neighboring contacts as well
        #[arg(long)]
        bare: bool,
        /// Problems after which a search is given up
        #[arg(long, default_value_t = 1_000_000)]
        most: u64,
    },
    /// The action of one contact over its place on the edge and its time
    Action {
        #[command(flatten)]
        all: Common,
        /// Which contact, counted from 1 along the path; without it the one with the greatest jump of the velocity
        #[arg(long)]
        contact: Option<usize>,
    },
    /// One obstacle changes its course: how far the contacts move, and how many have to be rewired
    Change {
        #[command(flatten)]
        all: Common,
        /// The contact whose obstacle changes; without it the one in the middle
        #[arg(long)]
        contact: Option<usize>,
        /// Change of its velocity, as in 0,0.4,0
        #[arg(long, value_delimiter = ',', allow_negative_numbers = true)]
        by: Vec<f64>,
        /// Time from which the change is known
        #[arg(long)]
        from: Option<f64>,
    },
    /// What is lost if a contact is replaced by the best of many random points
    Samples {
        #[command(flatten)]
        all: Common,
        /// Which contact, counted from 1 along the path; without it the one with the greatest jump of the velocity
        #[arg(long)]
        contact: Option<usize>,
        /// Largest number of points
        #[arg(long, default_value_t = 100_000)]
        most: usize,
        /// Repetitions
        #[arg(long, default_value_t = 100)]
        repeats: usize,
    },
    /// What is lost if the path can bend only at the times of a grid
    Steps {
        #[command(flatten)]
        all: Common,
        /// Finest grid
        #[arg(long, default_value_t = 1000)]
        most: usize,
    },
    /// How weaving comes to the path, and how often the cheapest way around an obstacle and that of the network are right
    Ways {
        #[command(flatten)]
        all: Common,
    },
}

#[derive(Args)]
struct Common {
    /// Map file, the name of an example such as city, or - for standard input
    map: PathBuf,
    /// The planner whose best path is looked at; for `rules` the one that makes the first paths
    #[arg(short, long, default_value = "apex-rrt-star")]
    planner: String,
    /// File with a path to look at in place of that one, in any form that `rrtisan path` reads. Not for `rules` and
    /// `search`, which make their own
    #[arg(long)]
    path: Option<PathBuf>,
    /// The first seed
    #[arg(long, default_value_t = 1)]
    seed: u64,
    /// Print the numbers as CSV
    #[arg(long, conflicts_with = "json")]
    csv: bool,
    /// Print everything as JSON, paths included
    #[arg(long)]
    json: bool,
    #[command(flatten)]
    tune: Tune,
}

/// Rows of cells, as CSV or in columns.
struct Table {
    head: Vec<&'static str>,
    rows: Vec<Vec<String>>,
}

impl Table {
    fn print(&self, csv: bool) {
        let all = || std::iter::once(self.head.iter().map(|h| h.to_string()).collect::<Vec<_>>()).chain(self.rows.iter().cloned());
        if csv {
            for r in all() {
                // Lists of obstacles have commas in them.
                let r: Vec<String> = r.iter().map(|c| if c.contains(',') { format!("\"{c}\"") } else { c.clone() }).collect();
                say(&format!("{}\n", r.join(",")));
            }
            return;
        }
        let wide: Vec<usize> = (0..self.head.len()).map(|k| all().map(|r| r[k].chars().count()).max().unwrap_or(0)).collect();
        for r in all() {
            // Words to the left, numbers to the right.
            let line: Vec<String> = r
                .iter()
                .enumerate()
                .map(|(k, c)| {
                    let words = self.rows.first().is_some_and(|r| r[k].parse::<f64>().is_err() && r[k] != "-");
                    let gap = " ".repeat(wide[k] - c.chars().count());
                    if words { format!("{c}{gap}") } else { format!("{gap}{c}") }
                })
                .collect();
            say(&format!("{}\n", line.join("  ").trim_end()));
        }
    }
}

fn name(s: &Scene, v: &Value) -> String {
    let i = v.as_u64().unwrap_or(0) as usize;
    // A corner between two edges belongs to none.
    s.obstacles.get(i).map_or("?".into(), |o| if o.name.is_empty() { (i + 1).to_string() } else { o.name.clone() })
}

/// The order of the contacts in words: every obstacle once in a row, with the edges on it.
fn order(s: &Scene, v: &Value) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut last = None;
    for c in v.as_array().into_iter().flatten() {
        if last.as_ref() == Some(&c[0])
            && let Some(o) = out.last_mut()
        {
            o.push_str(&format!(" {}", c[1]));
        } else {
            out.push(format!("{} {}", name(s, &c[0]), c[1]));
        }
        last = Some(c[0].clone());
    }
    out.join(", ")
}

fn num(v: &Value, digits: usize) -> String {
    v.as_f64().map_or("-".into(), |x| told(x, digits))
}

/// The same with a number of digits that suits small and large ones.
fn fine(v: &Value) -> String {
    v.as_f64().map_or("-".into(), |x| if x != 0.0 && x.abs() < 1e-3 { format!("{x:.2e}") } else { format!("{x:.4}") })
}

fn many(n: u64, one: &str, more: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { more })
}

fn times(n: usize) -> String {
    if n == 1 { "once".into() } else { format!("{n} times") }
}

/// The points of the path file, in any of the forms that `rrtisan path` reads.
fn points(a: &Common) -> Result<Option<Vec<Vec<f64>>>, String> {
    let Some(p) = &a.path else { return Ok(None) };
    let text = bytes(p)?;
    crate::path::read(&String::from_utf8_lossy(&text))
        .map_err(|e| format!("{}: {e}", p.display()))?
        .map(|r| Some(r.points))
        .ok_or_else(|| format!("{}: there is no path in it", p.display()))
}

pub fn lab(l: &Lab) -> Result<bool, String> {
    if let What::Rules { all, .. } | What::Search { all, .. } = &l.what
        && all.path.is_some()
    {
        return Err("this study makes its own paths, so --path means nothing to it".into());
    }
    let (a, ask) = match &l.what {
        What::Contacts { all } => (all, Study::Contacts { path: points(all)? }),
        What::Rules { all, runs, tries } => (all, Study::Rules { runs: *runs, tries: *tries }),
        What::Search { all, only, bare, most } => {
            let sets = only.iter().map(|s| s.split(',').map(|n| n.trim().to_string()).collect()).collect();
            (all, Study::Search { sets, bare: *bare, most: *most })
        }
        What::Action { all, contact } => (all, Study::Action { path: points(all)?, contact: *contact }),
        What::Change { all, contact, by, from } => {
            let by = match by[..] {
                [] => None,
                [x, y] => Some([x, y, 0.0]),
                [x, y, z] => Some([x, y, z]),
                _ => return Err("--by takes two or three numbers".into()),
            };
            (all, Study::Change { path: points(all)?, contact: *contact, by: by.map(|b| Pt(rrtisan_engine::math::v3(b[0], b[1], b[2]))), from: *from })
        }
        What::Samples { all, contact, most, repeats } => (all, Study::Samples { path: points(all)?, contact: *contact, most: *most, repeats: *repeats }),
        What::Steps { all, most } => (all, Study::Steps { path: points(all)?, most: *most }),
        What::Ways { all } => (all, Study::Ways { path: points(all)? }),
    };
    let s = with_margin(read_map(&a.map)?, a.tune.margin);
    let mut set = a.tune.settings(&planner(&a.planner)?, seeds(a.seed, 1)?.start)?;
    a.tune.used(&[(set.clone(), s.moving())])?;
    // The best path is what most of them are about, not the first one.
    set.stop_at_goal = false;
    let t = Instant::now();
    let r = study(&s, &set, &ask, &|| t.elapsed().as_secs_f64() * 1000.0, &|_, _| true)?;
    if a.json {
        say(&format!("{}\n", json!({ "version": env!("CARGO_PKG_VERSION"), "study": r })));
        return Ok(true);
    }
    show(&s, &ask, &r, a.csv);
    Ok(true)
}

fn show(s: &Scene, ask: &Study, r: &Value, csv: bool) {
    let list = |k: &str| r[k].as_array().cloned().unwrap_or_default();
    // What belongs to the whole stands above the table, and not in a CSV file.
    let above = |text: String| {
        if !csv {
            say(&format!("{text}\n\n"));
        }
    };
    let head = |h: &[&'static str], rows: Vec<Vec<String>>| Table { head: h.to_vec(), rows }.print(csv);
    match ask {
        Study::Contacts { .. } => {
            above(format!("cost {}, {} contacts", num(&r["cost"], 6), list("contacts").len()));
            let rows = list("contacts")
                .iter()
                .enumerate()
                .map(|(k, c)| {
                    vec![
                        name(s, &c["obstacle"]),
                        (k + 1).to_string(),
                        c["edge"].to_string(),
                        num(&c["at"][3], 4),
                        num(&c["before"], 6),
                        num(&c["after"], 6),
                        num(&c["along"][0], 6),
                        num(&c["along"][1], 6),
                        num(&c["jump"], 4),
                    ]
                })
                .collect();
            head(&["obstacle", "contact", "edge", "time", "speed_before", "speed_after", "along_before", "along_after", "jump"], rows);
        }
        Study::Rules { .. } => {
            let runs = list("runs");
            let best = r["best"].as_f64().unwrap_or(f64::NAN);
            if csv {
                let rows = runs
                    .iter()
                    .map(|x| {
                        ["seed", "first", "shortcut", "contracted", "tight", "taut", "order"]
                            .iter()
                            .map(|k| if x[k].is_null() { String::new() } else { x[k].to_string() })
                            .collect()
                    })
                    .collect();
                head(&["seed", "first", "shortcut", "contracted", "tight", "taut", "order"], rows);
                return;
            }
            above(format!("{} first paths of {}, best {best:.6}", runs.len(), r["planner"].as_str().unwrap_or("")));
            let rows = [("first path", "first"), ("random shortcuts", "shortcut"), ("contraction", "contracted"), ("contact rewiring", "tight")]
                .iter()
                .map(|(label, k)| {
                    let v = sorted(runs.iter().filter_map(|x| x[k].as_f64()));
                    let over = |x: f64| 100.0 * (x / best - 1.0);
                    let within = |p: f64| 100.0 * v.iter().filter(|x| over(**x) <= p).count() as f64 / v.len() as f64;
                    let q = |p: f64| format!("{:.2}", over(quantile(&v, p)));
                    vec![label.to_string(), q(0.25), q(0.5), q(0.75), format!("{:.1}", within(1.0)), format!("{:.1}", within(2.0))]
                })
                .collect();
            head(&["rule", "25% over best", "median", "75%", "% within 1%", "% within 2%"], rows);
            say("\n");
            let orders = list("orders");
            let rows = orders
                .iter()
                .take(10)
                .map(|o| {
                    vec![
                        num(&o["cost"], 6),
                        o["runs"].to_string(),
                        o["contacts"].as_array().map_or(0, Vec::len).to_string(),
                        num(&o["before"], 1),
                        order(s, &o["contacts"]),
                    ]
                })
                .collect();
            head(&["cost", "runs", "contacts", "before", "order"], rows);
            if orders.len() > 10 {
                say(&format!("and {} orders more\n", orders.len() - 10));
            }
        }
        Study::Search { bare, .. } => {
            let problems = |v: &Value| if v.is_null() { "-".to_string() } else { format!("{}{}", if v["done"] == true { "" } else { "> " }, v["problems"]) };
            let rows = list("sets")
                .iter()
                .map(|x| {
                    let names: Vec<String> = x["obstacles"].as_array().into_iter().flatten().map(|o| name(s, o)).collect();
                    let mut row =
                        vec![names.join(", "), x["edges"].to_string(), x["ruled"]["open"].as_array().map_or(0, Vec::len).to_string(), problems(&x["ruled"])];
                    if *bare {
                        row.push(problems(&x["bare"]));
                    }
                    row.extend([x["contacts"].to_string(), num(&x["cost"], 6)]);
                    row
                })
                .collect();
            let h: &[&'static str] = if *bare {
                &["obstacles", "edges", "longest", "problems", "without_rule", "contacts", "cost"]
            } else {
                &["obstacles", "edges", "longest", "problems", "contacts", "cost"]
            };
            head(h, rows);
        }
        Study::Action { .. } => {
            above(format!(
                "contact {} of {}, on {}: least {} at {} along the edge and the time {}",
                r["contact"],
                r["contacts"],
                name(s, &r["obstacle"]),
                num(&r["least"], 6),
                num(&r["best"][0], 4),
                num(&r["best"][1], 4)
            ));
            // The whole field is for a program; a person sees a coarse one.
            let (ss, ts, rows) = (list("s"), list("t"), list("more"));
            if csv {
                let rows = ts
                    .iter()
                    .zip(&rows)
                    .flat_map(|(t, r)| {
                        ss.iter().zip(r.as_array().cloned().unwrap_or_default()).map(move |(s, x)| vec![s.to_string(), t.to_string(), x.to_string()])
                    })
                    .collect();
                head(&["place", "time", "more"], rows);
                return;
            }
            let few = |n: usize| -> Vec<usize> { if n < 8 { (0..n).collect() } else { (0..7).map(|k| k * (n - 1) / 6).collect() } };
            say(&format!("{:>10}  {}\n", "time", few(ss.len()).iter().map(|&k| format!("{:>9}", num(&ss[k], 3))).collect::<Vec<_>>().join(" ")));
            for k in few(ts.len()) {
                say(&format!(
                    "{:>10}  {}\n",
                    num(&ts[k], 3),
                    few(ss.len()).iter().map(|&j| format!("{:>9}", num(&rows[k][j], 3))).collect::<Vec<_>>().join(" ")
                ));
            }
        }
        Study::Change { .. } => {
            above(format!(
                "{} at contact {} changes by ({}, {}, {}) from {} on: the best path costs {} less than the old contacts, at {}",
                name(s, &r["obstacle"]),
                r["contact"],
                num(&r["by"][0], 3),
                num(&r["by"][1], 3),
                num(&r["by"][2], 3),
                num(&r["from"], 3),
                fine(&r["gain"]),
                num(&r["cost"], 6)
            ));
            let rows = list("contacts")
                .iter()
                .enumerate()
                .map(|(k, c)| vec![name(s, &c["obstacle"]), (k + 1).to_string(), fine(&c["moved"]), fine(&c["bound"])])
                .collect();
            head(&["obstacle", "contact", "moved", "bound"], rows);
            if !csv {
                say("\n");
                head(&["contacts_rewired", "% recovered"], list("intervals").iter().map(|x| vec![x["contacts"].to_string(), num(&x["share"], 1)]).collect());
            }
        }
        Study::Samples { .. } => {
            above(format!(
                "contact {} of {}, on {}; the loss should fall with the power {}",
                r["contact"],
                r["contacts"],
                name(s, &r["obstacle"]),
                num(&r["slope"], 3)
            ));
            head(
                &["points", "25%", "median", "75%"],
                list("rows").iter().map(|x| vec![x["samples"].to_string(), fine(&x["low"]), fine(&x["middle"]), fine(&x["high"])]).collect(),
            );
        }
        Study::Steps { .. } => {
            above(format!(
                "cost {} with {} contacts; the loss should stay below {} times the square of the step",
                num(&r["cost"], 6),
                r["contacts"],
                num(&json!(r["trace"].as_f64().unwrap_or(0.0) / 8.0), 1)
            ));
            let rows = list("rows");
            // A dozen of them tell it; CSV has all.
            let every = if csv { 1 } else { rows.len().div_ceil(12).max(1) };
            head(&["steps", "loss", "bound"], rows.iter().step_by(every).map(|x| vec![x["steps"].to_string(), fine(&x["loss"]), fine(&x["bound"])]).collect());
        }
        Study::Ways { .. } => {
            let turns = list("turns");
            // The way with the least cost, or the one that the network finds most likely.
            let first = |x: &Value, key: &str, sign: f64| {
                let all: Vec<f64> = x["ways"].as_array().map_or(vec![], |w| w.iter().map(|w| sign * w[key].as_f64().unwrap_or(f64::INFINITY)).collect());
                (0..all.len()).min_by(|&a, &b| all[a].total_cmp(&all[b])).unwrap_or(0) as u64
            };
            let right = |rows: &[Value], key: &str, sign: f64| rows.iter().filter(|x| x["right"].as_u64() == Some(first(x, key, sign))).count();
            // Where there is one way only, nobody has to choose.
            let open = |t: &Value| -> Vec<Value> {
                t["rows"].as_array().map_or(vec![], |r| r.iter().filter(|x| x["ways"].as_array().is_some_and(|w| w.len() > 1)).cloned().collect())
            };
            let all: Vec<Value> = turns.iter().flat_map(open).collect();
            above(format!(
                "cost {} after {} and {}; of {} the cheapest way was the right one {}, and that of the network {}",
                num(&r["cost"], 6),
                many(r["tries"].as_u64().unwrap_or(0), "try", "tries"),
                many(r["drafts"].as_u64().unwrap_or(0), "draft", "drafts"),
                many(all.len() as u64, "choice", "choices"),
                times(right(&all, "cost", 1.0)),
                times(right(&all, "share", -1.0))
            ));
            let rows = turns
                .iter()
                .map(|t| {
                    let rows = open(t);
                    // A try from nothing begins with the straight way.
                    let whole = t["rows"].get(0).is_some_and(|x| x["draft"].as_array().is_some_and(|d| d.len() == 2));
                    vec![
                        t["tries"].to_string(),
                        t["drafts"].to_string(),
                        if whole { "whole" } else { "stretch" }.to_string(),
                        rows.len().to_string(),
                        right(&rows, "cost", 1.0).to_string(),
                        right(&rows, "share", -1.0).to_string(),
                        num(&t["cost"], 6),
                        format!("{:.3}", 100.0 * (t["cost"].as_f64().unwrap_or(f64::NAN) / r["cost"].as_f64().unwrap_or(f64::NAN) - 1.0)),
                    ]
                })
                .collect();
            head(&["try", "drafts", "woven", "choices", "cheapest", "network", "cost", "% over best"], rows);
        }
    }
}
