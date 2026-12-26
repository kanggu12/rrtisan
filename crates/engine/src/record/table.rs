//! What many runs have in common: the quarters of a planner on a map, who beats whom, how planners do over several maps,
//! and tables of that for a paper. The commands, the pages and scripts all take them from here.

use crate::record::log::Line;
use serde::{Deserialize, Serialize};

/// A map, and what each planner did on it: its name as it is shown, and its runs in the order of their seeds.
pub type Field = (String, Vec<(String, Vec<Line>)>);

/// Value below which the share `p` of a sorted list lies.
pub fn quantile(v: &[f64], p: f64) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    let x = p * (v.len() - 1) as f64;
    let (i, r) = (x.floor() as usize, x.fract());
    if i + 1 < v.len() { v[i] + (v[i + 1] - v[i]) * r } else { v[i] }
}

pub fn sorted(v: impl Iterator<Item = f64>) -> Vec<f64> {
    let mut v: Vec<f64> = v.collect();
    v.sort_by(f64::total_cmp);
    v
}

/// How values are spread. Without any all of them are NaN, which is `null` in JSON.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Spread {
    pub min: f64,
    pub q1: f64,
    pub median: f64,
    pub q3: f64,
    pub max: f64,
    pub mean: f64,
}

impl Spread {
    fn of(v: impl Iterator<Item = f64>) -> Spread {
        let v = sorted(v.filter(|x| !x.is_nan()));
        let q = |p| quantile(&v, p);
        let mean = if v.is_empty() { f64::NAN } else { v.iter().sum::<f64>() / v.len() as f64 };
        Spread { min: q(0.0), q1: q(0.25), median: q(0.5), q3: q(0.75), max: q(1.0), mean }
    }

    /// The one value that stands for all.
    fn middle(&self, mean: bool) -> f64 {
        if mean { self.mean } else { self.median }
    }
}

/// The runs of one planner on one map.
#[derive(Clone, Debug, Serialize)]
pub struct Row {
    pub runs: usize,
    pub solved: usize,
    /// Paths that failed the check.
    pub wrong: usize,
    pub cost: Spread,
    pub first_ms: Spread,
    pub time_ms: Spread,
    pub samples: Spread,
    pub checks: Spread,
}

impl Row {
    pub fn of(runs: &[Line]) -> Row {
        Row {
            runs: runs.len(),
            solved: runs.iter().filter(|r| r.ok).count(),
            // It is a path without a cost as well if it has no times where obstacles move.
            wrong: runs.iter().filter(|r| !r.ok && r.segments > 0).count(),
            cost: Spread::of(runs.iter().filter(|r| r.ok).filter_map(|r| r.cost)),
            first_ms: Spread::of(runs.iter().filter_map(|r| r.first_ms)),
            time_ms: Spread::of(runs.iter().map(|r| r.plan_ms + r.post_ms)),
            samples: Spread::of(runs.iter().filter_map(|r| r.samples).map(|n| n as f64)),
            checks: Spread::of(runs.iter().filter_map(|r| r.checks).map(|n| n as f64)),
        }
    }
}

/// What a planner did over all the maps that it took part in.
#[derive(Clone, Debug, Serialize)]
pub struct Over {
    pub name: String,
    pub runs: usize,
    pub solved: usize,
    pub maps: usize,
    /// The median over the maps on which it found a path: by what share its median cost lies over the best cost that any run
    /// of the comparison has on that map.
    pub over_best: f64,
}

/// `mean` takes the averages in place of the medians.
pub fn over(fields: &[Field], mean: bool) -> Vec<Over> {
    let mut names: Vec<&str> = Vec::new();
    for (n, _) in fields.iter().flat_map(|f| &f.1) {
        if !names.contains(&n.as_str()) {
            names.push(n);
        }
    }
    let costs = |r: &[Line]| Row::of(r).cost;
    let one = |name: &str| {
        let mut o = Over { name: name.into(), runs: 0, solved: 0, maps: 0, over_best: f64::NAN };
        let mut shares = Vec::new();
        for (_, rows) in fields {
            // NaN, which a planner without any path has, is never the least.
            let best = rows.iter().map(|r| costs(&r.1).min).fold(f64::INFINITY, f64::min);
            for (_, runs) in rows.iter().filter(|r| r.0 == name) {
                o.maps += 1;
                o.runs += runs.len();
                o.solved += runs.iter().filter(|r| r.ok).count();
                // Where the start is the goal every path costs nothing, and there is no share of that.
                shares.extend(Some(costs(runs).middle(mean)).filter(|c| best > 0.0 && c.is_finite()).map(|c| c / best - 1.0));
            }
        }
        o.over_best = quantile(&sorted(shares.into_iter()), 0.5);
        o
    };
    names.into_iter().map(one).collect()
}

/// The share of seeds on which `a` finds a better path than `b`. A path beats none, and a draw gives half a point. A seed on
/// which neither has a path says nothing about them.
pub fn duel(a: &[Line], b: &[Line]) -> Option<f64> {
    // A planner without a seed has one run, which meets every run of the other.
    let n = if a.len() == 1 || b.len() == 1 { a.len().max(b.len()) } else { a.len().min(b.len()) };
    let of = |r: &[Line], i: usize| r[if r.len() == 1 { 0 } else { i }].cost.filter(|_| r[if r.len() == 1 { 0 } else { i }].ok);
    let point = |i| match (of(a, i), of(b, i)) {
        (None, None) => None,
        // Equal up to a millionth is a draw.
        (Some(x), Some(y)) if (x - y).abs() <= 1e-6 * x.abs().max(y.abs()) => Some(0.5),
        (Some(x), Some(y)) => Some((x < y) as u8 as f64),
        (x, _) => Some(x.is_some() as u8 as f64),
    };
    if a.is_empty() || b.is_empty() {
        return None;
    }
    let points: Vec<f64> = (0..n).filter_map(point).collect();
    (!points.is_empty()).then(|| points.iter().sum::<f64>() / points.len() as f64)
}

/// Every planner of a map against every other one, row by row.
pub fn duels(f: &Field) -> Vec<Vec<Option<f64>>> {
    f.1.iter().enumerate().map(|(i, a)| f.1.iter().enumerate().map(|(j, b)| if i == j { None } else { duel(&a.1, &b.1) }).collect()).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Form {
    Latex,
    Markdown,
}

/// A number as people read it: digits in groups of three, and a dash where there is none.
fn number(x: f64, digits: usize) -> String {
    if !x.is_finite() {
        return "–".into();
    }
    let s = format!("{:.digits$}", x.abs());
    let (whole, rest) = s.split_at(s.find('.').unwrap_or(s.len()));
    let grouped: Vec<&str> = whole.as_bytes().rchunks(3).rev().map(|c| std::str::from_utf8(c).unwrap_or_default()).collect();
    // What is nothing after rounding has no sign.
    let sign = if x < 0.0 && s.bytes().any(|b| (b'1'..=b'9').contains(&b)) { "-" } else { "" };
    format!("{sign}{}{rest}", grouped.join(","))
}

/// A table for a paper. One map gives a row for each planner, several give a row for each map and a column for each planner.
/// The best cost is bold. `mean` prints averages with the least and the greatest in place of medians with the quartiles.
pub fn text(fields: &[Field], form: Form, mean: bool) -> String {
    let latex = form == Form::Latex;
    // Names come from people, and what is a sign of the language in them has to stay a letter.
    let plain = |s: &str| {
        s.chars().fold(String::new(), |t, c| match (latex, c) {
            (true, '*') => t + "$^*$",
            (true, '\\') => t + "\\textbackslash{}",
            (true, '~' | '^') => t + "\\" + &c.to_string() + "{}",
            (true, '&' | '%' | '$' | '#' | '_' | '{' | '}') | (false, '*' | '|' | '_' | '\\' | '`' | '<' | '[') => t + "\\" + &c.to_string(),
            _ if c.is_control() => t + " ",
            _ => t + &c.to_string(),
        })
    };
    let bold = |s: String| if latex { format!("\\textbf{{{s}}}") } else { format!("**{s}**") };
    let (dash, percent) = if latex { ("--", "\\,\\%") } else { ("–", " %") };
    let line = |cells: Vec<String>| if latex { format!("{} \\\\\n", cells.join(" & ")) } else { format!("| {} |\n", cells.join(" | ")) };
    let value = |x: f64, digits: usize| if x.is_finite() { number(x, digits) } else { dash.into() };
    let frame = |head: Vec<String>, rows: Vec<String>, last: Vec<String>| {
        let n = head.len() - 1;
        if latex {
            let last = if last.is_empty() { String::new() } else { format!("\\midrule\n{}", last.concat()) };
            format!("\\begin{{tabular}}{{l{}}}\n\\toprule\n{}\\midrule\n{}{last}\\bottomrule\n\\end{{tabular}}\n", "r".repeat(n), line(head), rows.concat())
        } else {
            format!("{}| :--- |{}\n{}{}", line(head), " ---: |".repeat(n), rows.concat(), last.concat())
        }
    };
    if let [(_, planners)] = fields {
        let rows: Vec<Row> = planners.iter().map(|p| Row::of(&p.1)).collect();
        // A planner without a path has no cost, and is not the best one for it.
        let best = value(rows.iter().map(|r| r.cost.middle(mean)).fold(f64::NAN, f64::min), 2);
        // The middle of a few would pass for the middle of all.
        let of = if rows.iter().all(|r| r.solved == r.runs) { "Cost" } else { "Cost of solved" };
        let rows = planners.iter().zip(&rows).map(|((name, _), r)| {
            let mid = value(r.cost.middle(mean), 2);
            let (lo, hi) = if mean { (r.cost.min, r.cost.max) } else { (r.cost.q1, r.cost.q3) };
            let cost = if r.solved == 0 { mid.clone() } else { format!("{mid} ({}{dash}{})", value(lo, 2), value(hi, 2)) };
            line(vec![
                plain(name),
                format!("{}/{}", r.solved, r.runs),
                // Equal as they are printed is equal.
                if r.solved > 0 && mid == best { bold(cost) } else { cost },
                value(r.time_ms.middle(mean), 2),
                value(r.samples.middle(mean), 0),
                value(r.checks.middle(mean), 0),
            ])
        });
        let cost = format!("{of}, {}", if mean { "average (range)" } else { "median (quartiles)" });
        let head = ["Planner", "Solved", &cost, "Time (ms)", "Samples", "Checks"].map(String::from).to_vec();
        return frame(head, rows.collect(), Vec::new());
    }
    let all = over(fields, mean);
    let rows = fields.iter().map(|(map, planners)| {
        let rows: Vec<Option<Row>> = all.iter().map(|o| planners.iter().find(|p| p.0 == o.name).map(|p| Row::of(&p.1))).collect();
        let best = value(rows.iter().flatten().map(|r| r.cost.middle(mean)).fold(f64::NAN, f64::min), 2);
        let cell = |r: &Option<Row>| match r {
            // It cannot take this map.
            None => String::new(),
            Some(r) => {
                let mid = value(r.cost.middle(mean), 2);
                let mid = if r.solved > 0 && mid == best { bold(mid) } else { mid };
                // The middle of a few would pass for the middle of all.
                if r.solved < r.runs { format!("{mid} ({}/{})", r.solved, r.runs) } else { mid }
            }
        };
        line([plain(map)].into_iter().chain(rows.iter().map(cell)).collect())
    });
    let head = ["Map".to_string()].into_iter().chain(all.iter().map(|o| plain(&o.name))).collect();
    let share = |name: &str, f: &dyn Fn(&Over) -> f64| {
        line(
            [name.to_string()]
                .into_iter()
                .chain(all.iter().map(|o| Some(f(o) * 100.0).filter(|x| x.is_finite()).map_or(dash.into(), |x| number(x, 1) + percent)))
                .collect(),
        )
    };
    let last = vec![share("Solved", &|o| o.solved as f64 / o.runs as f64), share("Over the best", &|o| o.over_best)];
    frame(head, rows.collect(), last)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs of these costs, where 0 stands for no path.
    fn runs(costs: &[f64]) -> Vec<Line> {
        let one = |&c: &f64| {
            let (ok, cost) = (c > 0.0, (c > 0.0).then_some(c));
            Line {
                ok,
                cost,
                length: c,
                clearance: None,
                plan_ms: 2.0,
                post_ms: 0.5,
                first_ms: cost,
                samples: Some(9),
                nodes: None,
                checks: None,
                segments: ok as usize,
                gains: Vec::new(),
            }
        };
        costs.iter().map(one).collect()
    }

    #[test]
    fn a_duel_counts_draws_and_missing_paths() {
        assert_eq!(duel(&runs(&[1.0, 1.0, 0.0, 0.0]), &runs(&[2.0, 1.0, 5.0, 0.0])), Some(0.5));
        // Where neither has a path nobody wins.
        assert_eq!(duel(&runs(&[0.0, 0.0, 0.0]), &runs(&[5.0, 0.0, 0.0])), Some(0.0));
        assert_eq!(duel(&runs(&[0.0, 0.0]), &runs(&[0.0, 0.0])), None);
        // One run for all seeds.
        assert_eq!(duel(&runs(&[2.0]), &runs(&[1.0, 3.0, 3.0, 3.0])), Some(0.75));
        assert_eq!(duel(&runs(&[1.0, 3.0, 3.0, 3.0]), &runs(&[2.0])), Some(0.25));
        assert_eq!(duel(&runs(&[]), &runs(&[2.0])), None);
    }

    #[test]
    fn several_maps_have_a_sum() {
        let f = [
            ("a".to_string(), vec![("A".to_string(), runs(&[10.0, 12.0])), ("B".into(), runs(&[20.0, 0.0]))]),
            ("b".to_string(), vec![("A".to_string(), runs(&[100.0, 100.0]))]),
        ];
        let o = over(&f, false);
        assert_eq!((o[0].maps, o[0].solved, o[1].maps, o[1].solved), (2, 4, 1, 1));
        // The middle of 10 % on the first map and nothing on the second, and twice the best.
        assert!((o[0].over_best - 0.05).abs() < 1e-12 && (o[1].over_best - 1.0).abs() < 1e-12, "{o:?}");
        let t = text(&f, Form::Markdown, false);
        assert!(t.contains("| a | **11.00** | 20.00 (1/2) |\n| b | **100.00** |  |\n| Solved | 100.0 % | 50.0 % |"), "{t}");
    }

    #[test]
    fn names_cannot_break_a_table() {
        let f = [("m".to_string(), vec![("My_100% | RRT*".to_string(), runs(&[1234.5])), ("none".into(), runs(&[0.0]))])];
        let t = text(&f, Form::Latex, false);
        assert!(t.contains("My\\_100\\% | RRT$^*$ & 1/1 & \\textbf{1,234.50 (1,234.50--1,234.50)} & 2.50 & 9 & -- \\\\\nnone & 0/1 & -- & 2.50"), "{t}");
        assert!(text(&f, Form::Markdown, false).contains("| My\\_100% \\| RRT\\* | 1/1 |"));
    }

    #[test]
    fn a_table_says_of_which_runs_its_cost_is() {
        let of = |costs: &[f64]| [("m".to_string(), vec![("A".to_string(), runs(costs))])];
        assert!(text(&of(&[1.0, 2.0, 6.0]), Form::Markdown, false).contains("| Cost, median (quartiles) |"));
        let t = text(&of(&[1.0, 2.0, 6.0, 0.0]), Form::Markdown, true);
        assert!(t.contains("| Cost of solved, average (range) |") && t.contains("| 3/4 | **3.00 (1.00–6.00)** |"), "{t}");
    }

    #[test]
    fn numbers_are_grouped() {
        assert_eq!(["999", "1,000", "-1,234,567"].map(String::from), [999.0, 1000.0, -1234567.0].map(|x| number(x, 0)));
        assert_eq!(number(-0.001, 2), "0.00");
    }
}
