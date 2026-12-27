//! The finished program: its commands, and its server as browsers, scripts and strangers meet it.

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

fn rrtisan(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rrtisan")).args(args).stdin(Stdio::null()).output().unwrap()
}

/// What a command prints when all is well.
fn out(args: &[&str]) -> String {
    let o = rrtisan(args);
    assert!(o.status.success(), "{args:?}: {} {}", o.status, String::from_utf8_lossy(&o.stderr));
    String::from_utf8(o.stdout).unwrap()
}

/// What it says when it refuses.
fn refusal(args: &[&str]) -> String {
    let o = rrtisan(args);
    assert_eq!(o.status.code(), Some(2), "{args:?}: {}", String::from_utf8_lossy(&o.stdout));
    String::from_utf8(o.stderr).unwrap()
}

#[test]
fn a_run_says_the_same_as_text_and_as_json() {
    let text = out(&["run", "clutter", "-p", "apex-rrt-star", "--seed", "3"]);
    let v: Value = serde_json::from_str(&out(&["run", "clutter", "-p", "apex-rrt-star", "--seed", "3", "--json"])).unwrap();
    assert!(v["run"]["verdict"]["ok"].as_bool().unwrap() && text.contains("check       passed"), "{text}");
    assert!(text.contains(v["run"]["hash"].as_str().unwrap()), "{text}");
}

#[test]
fn wrong_settings_are_refused_before_anything_runs() {
    for (args, word) in [
        (&["run", "clutter", "--set", "planner=apex-rrt-star"][..], "--planner"),
        (&["bench", "clutter", "-r", "2", "-p", "rrt", "--set", "seed=4"], "--seed"),
        (&["bench", "clutter", "-r", "2", "-p", "apex-rrt-star,nobody"], "nobody"),
        (&["bench", "clutter", "-r", "0"], "0"),
        (&["bench", "clutter", "--seed", "18446744073709551615"], "seeds"),
        (&["bench", "clutter", "--plug", "rrt=true"], "built in"),
        (&["run", "city", "--margin", "nan"], "margin"),
        (&["run", "city", "--margin", "1e9"], "greater than the map"),
        (&["run", "clutter", "-p", "apex-rrt-star", "--set", "batch=1000000000000"], "batch"),
        (&["fly", "city", "-p", "bit-star", "--set", "per_batch=0"], "per_batch"),
        (&["run", "nowhere"], "nowhere"),
        (&["run", "/"], "is a folder"),
        (&["run", "-"], "nothing in it"),
        (&["run", "city", "-p", "nobody"], "choose one of rrt,"),
        (&["run", "city", "-p", "apex-rrt-star:again"], "rrtisan fly"),
        (&["fly", "city", "-p", "apex-rrt-star:never"], "cycle, again, once"),
        (&["run", "city", "--set", "samples=1e3"], "a whole number"),
        (&["run", "city", "--set", "sample=9"], "no setting \"sample\""),
        (&["run", "city", "--step", "-4", "-p", "rrt"], "step"),
        // What would change nothing.
        (&["run", "clutter", "-p", "a-star", "--samples", "9"], "--samples means nothing to A*"),
        (&["run", "clutter", "-p", "rrt", "--set", "pace=3"], "moving obstacles"),
        (&["run", "clutter", "-p", "apex-rrt-star", "--set", "weave=0", "--set", "guess=0.3"], "weave"),
        (&["run", "clutter", "--set", "post_mode=repeat"], "without post"),
        // Also where nobody was named, and for one planner alone.
        (&["bench", "clutter", "--set", "pace=5"], "moving obstacles"),
        (&["bench", "clutter", "--set", "speed=9"], "speed means nothing"),
        (&["bench", "clutter", "-p", "rrt-star,a-star:gamma=3"], "gamma means nothing to A*"),
        (&["bench", "clutter", "-p", "rrt-star:gamma=x"], "must be a number"),
        (&["run", "clutter", "-p", "rrt-star:gamma=2+reach=4"], "--set gamma=2 --set reach=4"),
        (&["run", "papers"], "rrtisan bench"),
        (&["path", "clutter", "Cargo.toml"], "no path in it"),
        (&["path", "clutter", "-", "--set", "step=3"], "step means nothing"),
        (&["map", "free", "-"], "standard input"),
        (&["run", "clutter", "--gusts", "2"], "--wind"),
        (&["map", "random", "maze", "-", "--moving", "0.5"], "--moving"),
        (&["map", "random", "maze", "-", "--count", "9000"], "9000"),
        // The last map is looked at before the first one is planned on.
        (&["bench", "city", "clutter", "-p", "sipp"], "clutter: SIPP needs moving obstacles"),
        (&["bench", "city", "city", "--ompl-log", "/nowhere"], "city.log"),
        (&["wind", "lanes", "--margins", "0.8,99"], "margin 99"),
    ] {
        let e = refusal(args);
        assert!(e.contains(word), "{args:?}: {e}");
    }
}

#[test]
fn a_table_has_a_row_for_every_planner() {
    let t = out(&["bench", "clutter", "-r", "3", "-p", "apex-rrt-star, a-star"]);
    assert!(t.contains("ApexRRT*") && t.contains("3/3") && t.contains("1/1"), "{t}");
    let c = out(&["bench", "clutter", "-r", "2", "-p", "rrt", "--csv"]);
    assert!(c.lines().count() == 3 && c.lines().all(|l| l.split(',').count() == 15), "{c}");
    let s = out(&["bench", "clutter", "-r", "3", "-p", "rrt-star", "--set", "unlimited=true", "--set", "mutual=true", "--spread"]);
    assert!(s.contains("least") && s.contains("average") && s.contains("greatest"), "{s}");
    assert!(out(&["bench", "clutter", "-r", "1", "-p", "rrt"]).contains(", 1 seed, "));
}

#[test]
fn every_experiment_gives_a_table() {
    for (args, first) in [
        (&["contacts", "city"][..], "obstacle,contact,"),
        (&["rules", "lanes", "-r", "5"], "seed,first,shortcut,contracted,tight,"),
        (&["search", "city", "--only", "3"], "obstacles,edges,"),
        (&["action", "city"], "place,time,more"),
        (&["change", "lanes", "--by", "0,0.4"], "obstacle,contact,moved,"),
        (&["samples", "city", "--repeats", "5", "--most", "1000"], "points,"),
        (&["steps", "city"], "steps,loss,bound"),
        (&["ways", "city"], "try,drafts,woven,"),
    ] {
        let t = out(&[&["study"], args, &["--csv"]].concat());
        // As many columns in every row as in the head, and at least one row.
        let n = t.lines().next().unwrap().split(',').count();
        assert!(t.starts_with(first) && t.lines().count() > 1 && t.lines().all(|l| l.split(',').count() == n), "{args:?}: {t}");
    }
    let v: Value = serde_json::from_str(&out(&["study", "contacts", "city", "--json"])).unwrap();
    assert!(v["study"]["contacts"].as_array().unwrap().len() + 2 == v["study"]["path"].as_array().unwrap().len(), "{v}");
    assert!(refusal(&["study", "steps", "clutter"]).contains("obstacles that move"));
}

#[test]
fn the_steps_of_a_search_end_at_its_cost() {
    let args = ["run", "clutter", "-p", "rrt-star", "--samples", "300", "--all-samples"];
    let t = out(&[&args[..], &["--steps"]].concat());
    // The head, the roots, and a line for every sample.
    assert!(t.starts_with("step,x,y,") && t.lines().count() == 302, "{}", t.lines().count());
    let v: Value = serde_json::from_str(&out(&[&args[..], &["--json"]].concat())).unwrap();
    let last = t.lines().rev().find_map(|l| l.rsplit(',').next().unwrap().parse::<f64>().ok()).unwrap();
    assert!((last - v["run"]["cost"].as_f64().unwrap()).abs() < 1e-3, "{last} {}", v["run"]["cost"]);
}

#[test]
fn planners_have_one_name_in_every_table() {
    let t = out(&["wind", "city", "-p", "rrt-star", "--speeds", "0", "-r", "1"]);
    assert!(t.contains("\nRRT* "), "{t}");
    let t = out(&["fly", "city", "-p", "apex-rrt-star:again", "-r", "1"]);
    assert!(t.contains("\nApexRRT*:again "), "{t}");
}

/// The columns of a row of `bench --csv`.
fn columns(args: &[&str], row: usize) -> Vec<String> {
    out(args).lines().nth(row).unwrap().split(',').map(String::from).collect()
}

#[test]
fn a_run_without_a_path_has_no_length() {
    let r = columns(&["bench", "spiral", "-p", "rrt", "-r", "1", "--samples", "50", "--csv"], 1);
    assert_eq!((r[3].as_str(), r[4].as_str(), r[5].as_str()), ("false", "", ""));
}

/// What a table says of the settings can be given back to `--set`.
#[test]
fn a_row_has_the_settings_that_its_planner_takes() {
    let args = ["bench", "pass", "-p", "rrt,rrt-connect", "-r", "1", "--set", "goal_bias=0", "--samples", "200000", "--csv"];
    assert_eq!((columns(&args, 1).pop().unwrap(), columns(&args, 2).pop().unwrap()), ("goal_bias=0 samples=200000".into(), "samples=200000".into()));
}

#[test]
fn one_planner_can_take_part_with_several_settings() {
    let args = ["bench", "clutter", "-p", "rrt-star,rrt-star:gamma=390+reach=72", "-r", "2", "--samples", "900"];
    let t = out(&args);
    assert!(t.contains("\nRRT* ") && t.contains("\nRRT* gamma=390 reach=72 "), "{t}");
    let v: Value = serde_json::from_str(&out(&[&args[..], &["--json"]].concat())).unwrap();
    let r = &v["rows"][1];
    assert_eq!((&r["planner"], &r["name"], &r["all"][0]["settings"]["gamma"]), (&json!("rrt-star"), &json!("RRT* gamma=390 reach=72"), &json!(390.0)));
    // Its own setting goes before the one for all.
    let args = ["bench", "clutter", "-p", "rrt,rrt:samples=50", "-r", "1", "--samples", "900", "--csv"];
    assert_eq!((columns(&args, 1).pop().unwrap(), columns(&args, 2).pop().unwrap()), ("samples=900".into(), "samples=50".into()));
}

#[test]
fn many_maps_have_a_sum_and_a_table() {
    let t = out(&["bench", "papers", "-p", "visibility-graph,rrt-connect", "-r", "2", "--samples", "200000", "--duels"]);
    let last: Vec<&str> = t.lines().rev().take(2).collect();
    assert!(last[1].starts_with("Visibility Graph") && last[1].contains("10/10") && last[1].ends_with(" 0.00") && last[0].contains("20/20"), "{t}");
    let t = out(&["bench", "trap", "slit", "-p", "visibility-graph,rrt", "-r", "2", "--table", "markdown"]);
    assert!(t.starts_with("| Map | Visibility Graph | RRT |\n") && t.contains("| trap | **435.54** |") && t.contains("| Over the best | 0.0 % |"), "{t}");
    let t = out(&["bench", "trap", "-p", "visibility-graph,rrt-star", "-r", "2", "--table", "latex"]);
    assert!(t.contains("\\textbf{435.54 (435.54--435.54)}") && t.contains("RRT$^*$"), "{t}");
    let t = out(&["bench", "trap", "-p", "visibility-graph", "-r", "2", "--table", "markdown", "--spread"]);
    assert!(t.starts_with("| Planner | Solved | Cost, average (range) |"), "{t}");
}

#[test]
fn the_list_says_who_needs_motion() {
    let t = out(&["planners"]);
    let line = |id: &str| t.lines().find(|l| l.starts_with(&format!("{id} "))).unwrap();
    assert!(line("sipp").contains("only moving") && !line("rrt").contains("only"), "{t}");
}

#[test]
fn a_time_ends_the_search_unless_samples_do() {
    let run = |more: &[&str]| -> Value {
        serde_json::from_str(&out(&[&["run", "clutter", "-p", "rrt", "--all-samples", "--time-ms", "80", "--json"], more].concat())).unwrap()
    };
    let many = run(&[]);
    assert!(many["run"]["counts"]["samples"].as_u64() > Some(5000) && many["run"]["counts"]["plan_ms"].as_f64() >= Some(80.0), "{}", many["run"]["counts"]);
    for more in [&["--samples", "300"][..], &["--set", "samples=300"]] {
        assert_eq!(run(more)["run"]["counts"]["samples"], 300);
    }
}

#[test]
fn the_machine_is_the_same_for_people_and_programs() {
    let text = out(&["machine"]);
    let v: Value = serde_json::from_str(&out(&["machine", "--json"])).unwrap();
    assert!(v["threads"].as_u64().unwrap() > 0 && text.contains(&v["threads"].to_string()), "{text} {v}");
    // Either there is a card, or a reason why there is none.
    assert!(v["gpu"].is_string() != v["why"].is_string(), "{v}");
    assert!(text.contains(v["gpu"].as_str().or(v["why"].as_str()).unwrap()), "{text} {v}");
}

/// The answer to a command that reads its standard input.
fn told(args: &[&str], input: &str) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_rrtisan")).args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    c.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    c.wait_with_output().unwrap()
}

/// A robot that has to go around a square, and a long way to do it.
const SQUARE: &str = r#"{"format": "rrtmap", "version": 1, "dim": 2, "area": [[0, 0], [10, 10]], "start": [1, 5], "goal": [9, 5],
    "vehicle": {"radius": 0.5, "margin": 0, "speed": 1, "accel": 1}, "obstacles": [{"outline": [[4, 4], [6, 4], [6, 6], [4, 6]]}]}"#;
const AROUND: &str = "[[1, 5], [1, 1], [9, 1], [9, 5]]";

/// A file that is there for as long as something is done with it.
fn with_file<T>(name: &str, text: &str, f: impl Fn(&str) -> T) -> T {
    let path = std::env::temp_dir().join(format!("rrtisan-{}-{name}", std::process::id()));
    std::fs::write(&path, text).unwrap();
    let r = f(path.to_str().unwrap());
    std::fs::remove_file(&path).unwrap();
    r
}

#[test]
fn a_path_from_a_file_is_checked_improved_and_flown() {
    let text = |o: &Output| String::from_utf8_lossy(&o.stdout).into_owned();
    // As a table with a head, as a list with a name, and as what a run has printed.
    let run = String::from_utf8(told(&["run", "-", "--json"], SQUARE).stdout).unwrap();
    for (way, word) in
        [("x,y\n1,5\n1,1\n9,1\n9,5\n", "length      16.0000"), (&format!(r#"{{"name": "Mine", "path": {AROUND}}}"#), "Mine"), (&run, "RRT-Connect")]
    {
        let o = with_file("way", way, |f| told(&["path", "-", f], SQUARE));
        assert!(o.status.success() && text(&o).contains(word) && text(&o).contains("passed"), "{}", text(&o));
    }
    let o = with_file("long", AROUND, |f| told(&["path", "-", f, "--post", "contact", "--fly", "--json"], SQUARE));
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert!(v["run"]["cost"].as_f64().unwrap() < 9.0 && v["flight"]["seconds"].is_f64(), "{v}");
    let o = with_file("through", "1 5\n9 5\n", |f| told(&["path", "-", f], SQUARE));
    assert!(o.status.code() == Some(1) && text(&o).contains("failed"), "{}", text(&o));
    // Nothing was measured of one that ends elsewhere.
    let o = with_file("short", "1 5\n1 1\n", |f| told(&["path", "-", f], SQUARE));
    assert!(o.status.code() == Some(1) && !text(&o).contains("clearance"), "{}", text(&o));
}

/// A path with arcs stays one in its file, and is measured with other arcs where that is asked for.
#[test]
fn arcs_stay_with_a_path() {
    let text = |o: &Output| String::from_utf8_lossy(&o.stdout).into_owned();
    let arcs = ["--set", "turn=true", "--set", "turn_radius=0.8"];
    let run = told(&[&["run", "-", "-p", "apex-rrt-star", "--all-samples", "--json"], &arcs[..]].concat(), SQUARE);
    let v: Value = serde_json::from_slice(&run.stdout).unwrap();
    assert!(v["run"]["turn"] == json!({ "radius": 0.8 }) && v["run"]["curve"].as_array().unwrap().len() > v["run"]["path"].as_array().unwrap().len(), "{v}");
    let length = v["run"]["cost"].as_f64().unwrap();
    let run = String::from_utf8(run.stdout).unwrap();
    let said = |more: &[&str]| with_file("arcs", &run, |f| text(&told(&[&["path", "-", f], more].concat(), SQUARE)));
    let same = said(&[]);
    assert!(same.contains(&format!("length      {length:.4}\n")) && same.contains("a radius of 0.8") && same.contains("passed"), "{same}");
    let sharp = said(&["--set", "turn=false"]);
    assert!(!sharp.contains("radius") && !sharp.contains(&format!("length      {length:.4}\n")), "{sharp}");
    // A planner that turns on the spot says so, and so does a setting that has no effect.
    for (args, why) in [
        (&["run", "maze", "-p", "a-star", "--set", "turn=true"][..], "A* cannot plan for a vehicle that needs room to turn"),
        (&["run", "maze", "-p", "rrt", "--set", "turn_radius=5"][..], "turn_radius means nothing without turn"),
        (
            &["run", "city", "-p", "rrt", "--set", "turn=true", "--set", "turn_radius=5"][..],
            "turn_radius means nothing without a map that stands still; where obstacles move it is turn_accel",
        ),
    ] {
        let o = told(args, "");
        assert!(!o.status.success() && String::from_utf8_lossy(&o.stderr).contains(why), "{args:?}: {o:?}");
    }
}

#[test]
fn lines_are_free_or_not() {
    let o = with_file("square", SQUARE, |f| told(&["map", "free", f], &format!("[[[1, 5], [9, 5]], {AROUND}]\n[[[1, 5]]]\n")));
    assert_eq!(String::from_utf8(o.stdout).unwrap(), "[false,true]\n[true]\n");
}

#[test]
fn equal_planners_and_winds_are_counted_apart() {
    let t = out(&["wind", "city", "-p", "apex-rrt-star,apex-rrt-star", "--speeds", "0,0", "-r", "2", "--time-ms", "50"]);
    let rows: Vec<Vec<&str>> = t.lines().skip(2).map(|l| l.split_whitespace().collect()).collect();
    assert!(rows.len() == 2 && rows.iter().all(|r| r[3..].iter().all(|n| n.parse::<u32>().unwrap() <= 2)), "{t}");
}

#[test]
fn every_table_says_what_was_set() {
    let row = |args: &[&str], line: usize| -> Vec<String> {
        let t = out(args);
        let width = t.lines().next().unwrap().split(',').count();
        assert!(t.lines().all(|l| l.split(',').count() == width), "{t}");
        t.lines().nth(line).unwrap().split(',').map(String::from).collect()
    };
    let r = row(&["bench", "clutter", "-r", "1", "-p", "apex-rrt-star", "--post", "contact", "--step", "9", "--csv"], 1);
    assert_eq!(r.last().unwrap(), "post=contact step=9");
    let r = row(&["bench", "clutter", "-r", "1", "-p", "apex-rrt-star", "--csv"], 1);
    assert_eq!(r.last().unwrap(), "");
    let r = row(&["fly", "city", "-r", "2", "-p", "rrt-connect", "--step", "9", "--changes", "7", "--csv"], 2);
    assert_eq!((&r[..3], r.last().unwrap().as_str()), (&["rrt-connect".to_string(), "2".into(), "8".into()][..], "step=9"));
    // Two samples find no path in a city: there is no flight, and it still has its row.
    let r = row(&["wind", "city", "-r", "1", "-p", "rrt", "--speeds", "3", "--margins", "0.5", "--samples", "2", "--csv"], 1);
    assert_eq!((r[1].as_str(), r[3].as_str(), r[6].as_str(), r[7].as_str()), ("0.5", "3", "false", ""));
}

#[test]
fn maps_go_to_the_standard_output() {
    let m: Value = serde_json::from_str(&out(&["map", "random", "city", "-", "--count", "20"])).unwrap();
    assert_eq!(m["format"], "rrtmap");
}

/// A full disk must not look like a finished file.
#[test]
#[cfg(target_os = "linux")]
fn lost_output_is_a_failure() {
    let full = std::fs::OpenOptions::new().write(true).open("/dev/full").unwrap();
    let r = Command::new(env!("CARGO_BIN_EXE_rrtisan")).args(["run", "clutter", "--json"]).stdout(full).stderr(Stdio::piped()).output().unwrap();
    assert_eq!(r.status.code(), Some(2), "{}", String::from_utf8_lossy(&r.stderr));
}

/// A planner from outside that fails or breaks its word costs its own seeds and nothing else.
#[test]
#[cfg(unix)]
fn planners_from_outside_can_fail() {
    let call = |plug: &str, more: &[&str]| rrtisan(&[&["bench", "clutter", "-r", "2", "-p", "rrt-connect", "--plug", plug], more].concat());
    // The table with the others comes all the same, and then the command says who never answered.
    let bench = |plug: &str, more: &[&str]| {
        let o = call(plug, more);
        assert_eq!(o.status.code(), Some(2), "{plug}");
        assert!(String::from_utf8_lossy(&o.stderr).contains("no usable answer from Mine"), "{plug}: {}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8(o.stdout).unwrap()
    };
    let good = call(r#"My, "best"=cat > /dev/null; echo '{"path": [], "ms": 1.5}'"#, &["--csv"]);
    assert!(good.status.success());
    let good = String::from_utf8(good.stdout).unwrap();
    assert!(good.contains(r#""My, ""best""""#), "{good}");
    for plug in ["Mine=exit 3", "Mine=echo no", r#"Mine=echo '{"path": [], "ms": -7}'"#, r#"Mine=echo '{"path": [], "ms": "x"}'"#] {
        let t = bench(plug, &[]);
        assert!(t.contains("RRT-Connect") && t.contains("2/2") && t.contains("0/2"), "{plug}: {t}");
    }
    // One that never stops talking, and one that never answers.
    let t = Instant::now();
    assert!(bench("Mine=yes", &[]).contains("0/2"));
    assert!(bench("Mine=sleep 1000", &["--time-ms", "10"]).contains("0/2"));
    assert!(t.elapsed().as_secs() < 60, "{:?}", t.elapsed());
}

#[test]
#[cfg(unix)]
fn planners_from_outside_are_recorded_as_they_were_asked() {
    let mine = |answer: &str| format!("Mine=cat > /dev/null; echo '{answer}'");
    let around = mine(&format!(r#"{{"path": {AROUND}, "ms": 1.5, "samples": 40}}"#));
    // It can take part alone.
    let ask = |more: &[&str]| {
        let args = ["bench", "-", "-p", "Mine", "--plug", &around, "-r", "1", "--samples", "700", "--time-ms", "100", "--all-samples"];
        String::from_utf8(told(&[&args[..], more].concat(), SQUARE).stdout).unwrap()
    };
    let r: Vec<String> = ask(&["--csv"]).lines().nth(1).unwrap().split(',').map(String::from).collect();
    assert_eq!((r[4].as_str(), r[7].as_str(), &r[10..13]), ("16", "1.5", &["40".to_string(), "".into(), "".into()][..]));
    assert_eq!(r.last().unwrap(), "samples=700 stop_at_goal=false time_ms=100");
    let v: Value = serde_json::from_str(&ask(&["--post", "contact", "--json"])).unwrap();
    let r = &v["rows"][0]["all"][0];
    assert!(r["cost"].as_f64().unwrap() < 9.0 && r["settings"]["samples"] == 700 && v["rows"][0]["checks"]["median"].is_null(), "{r}");
    // A message on the wrong stream is shown.
    let o = rrtisan(&["bench", "clutter", "-p", "Mine", "--plug", "Mine=echo Loading the model", "-r", "1"]);
    assert!(String::from_utf8_lossy(&o.stderr).contains("not JSON: \"Loading the model\""), "{}", String::from_utf8_lossy(&o.stderr));
    // A path without times where obstacles move is a wrong one.
    let late = mine(r#"{"path": [[0, 0, 0], [1, 1, 1]]}"#);
    let o = rrtisan(&["bench", "city", "-p", "Mine", "--plug", &late, "-r", "2"]);
    assert!(o.status.code() == Some(1) && String::from_utf8_lossy(&o.stdout).contains("2 wrong"), "{}", String::from_utf8_lossy(&o.stdout));
}

/// What a program from outside has started ends with it, whether it answered or not.
#[test]
#[cfg(target_os = "linux")]
fn planners_from_outside_leave_nothing_running() {
    let note = std::env::temp_dir().join(format!("rrtisan-left-{}", std::process::id()));
    let left = |plug: &str| {
        let plug = format!("Mine={}", plug.replace("NOTE", note.to_str().unwrap()));
        let t = Instant::now();
        rrtisan(&["bench", "clutter", "-r", "1", "-p", "rrt-connect", "--time-ms", "10", "--plug", &plug]);
        assert!(t.elapsed().as_secs() < 30, "{plug}: {:?}", t.elapsed());
        let pid = std::fs::read_to_string(&note).unwrap();
        std::fs::remove_file(&note).unwrap();
        // One that has ended and that nobody has asked about yet is there by name only.
        let there = || std::fs::read_to_string(format!("/proc/{}/stat", pid.trim())).is_ok_and(|s| !s.contains(") Z "));
        // The system ends it a moment after it was told to, up to 0.1 s on a busy machine.
        let t = Instant::now();
        while there() && t.elapsed().as_secs() < 5 {
            std::thread::sleep(Duration::from_millis(5));
        }
        there()
    };
    // One that holds the pipe open, so that no end of the answer comes, and one that does not.
    assert!(!left("sleep 300 & echo $! > NOTE; echo '{\"path\": []}'"));
    assert!(!left("sleep 300 > /dev/null 2>&1 & echo $! > NOTE; echo '{\"path\": []}'"));
}

/// Improving a path is for flights as well: it changes the first path, and never to a dearer one.
#[test]
fn flights_take_the_improvement_that_was_asked_for() {
    let cost = |more: &[&str]| {
        let v: Value = serde_json::from_str(&out(&[&["fly", "city", "-p", "rrt-connect", "--json"], more].concat())).unwrap();
        v["flights"][0]["flown"]["steps"][0]["rest"].as_f64().unwrap()
    };
    assert!(cost(&["--post", "shortcut"]) < cost(&[]));
}

/// The program as a server, for as long as a test needs it.
struct Server(Child, u16);

impl Server {
    fn start() -> Server {
        let mut c = Command::new(env!("CARGO_BIN_EXE_rrtisan")).args(["serve", "--no-open", "--port", "0"]).stdout(Stdio::piped()).spawn().unwrap();
        let mut line = String::new();
        BufReader::new(c.stdout.take().unwrap()).read_line(&mut line).unwrap();
        let port = line.trim().rsplit(':').next().unwrap().parse().unwrap();
        Server(c, port)
    }

    fn open(&self) -> TcpStream {
        let s = TcpStream::connect(("127.0.0.1", self.1)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
        s
    }

    /// Sends some bytes and takes the whole answer.
    fn talk(&self, text: &str) -> String {
        let mut s = self.open();
        s.write_all(text.as_bytes()).unwrap();
        let mut b = Vec::new();
        s.read_to_end(&mut b).unwrap();
        String::from_utf8_lossy(&b).into_owned()
    }

    fn head(&self, first: &str, more: &str) -> String {
        format!("{first} HTTP/1.1\r\nHost: localhost:{}\r\nConnection: close\r\n{more}\r\n", self.1)
    }

    fn post(&self, ask: &Value, more: &str) -> String {
        let b = ask.to_string();
        self.talk(&(self.head("POST /api", &format!("Content-Length: {}\r\n{more}", b.len())) + &b))
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn long_run() -> Value {
    let map: Value = serde_json::from_str(include_str!("../../../examples/clutter.rrtmap")).unwrap();
    json!({ "op": "run", "map": map, "settings": { "planner": "rrt-star", "samples": 20_000_000, "stop_at_goal": false } })
}

#[test]
fn pages_and_answers_are_for_this_machine_only() {
    let s = Server::start();
    let page = s.talk(&s.head("GET /", ""));
    assert!(page.starts_with("HTTP/1.1 200") && page.contains("X-Frame-Options: DENY") && page.contains("frame-ancestors 'none'"), "{}", &page[..400]);
    assert!(s.post(&json!({ "op": "planners" }), "").contains("rrt-connect"));
    assert!(s.post(&json!({ "op": "machine" }), "").contains("\"threads\":"));
    for (text, status) in [
        (format!("GET / HTTP/1.1\r\nHost: elsewhere.example:{}\r\nConnection: close\r\n\r\n", s.1), 403),
        (s.head("GET /", "Origin: http://elsewhere.example\r\n"), 403),
        (s.head("GET /../Cargo.toml", ""), 404),
        (s.head("PUT /index.html", ""), 405),
        (s.head("POST /api", "Content-Length: +2\r\n") + "{}", 400),
        (s.head("POST /api", "Content-Length: 2\r\nContent-Length: 3\r\n") + "{}", 400),
        ("nonsense\r\n\r\n".into(), 400),
    ] {
        let a = s.talk(&text);
        assert!(a.starts_with(&format!("HTTP/1.1 {status}")), "{text}: {a}");
    }
}

/// The answer arrives although the client is still sending.
#[test]
fn a_body_that_is_too_large_gets_an_answer() {
    let s = Server::start();
    let n = 90 << 20;
    let mut c = s.open();
    c.write_all(s.head("POST /api", &format!("Content-Length: {n}\r\n")).as_bytes()).unwrap();
    let part = vec![b'x'; 1 << 20];
    (0..90).for_each(|_| c.write_all(&part).unwrap());
    let mut a = String::new();
    c.read_to_string(&mut a).unwrap();
    assert!(a.starts_with("HTTP/1.1 413"), "{a}");
}

#[test]
fn a_run_can_be_stopped_even_before_its_body_has_come() {
    let s = Server::start();
    let b = long_run().to_string();
    let mut c = s.open();
    c.write_all((s.head("POST /api", &format!("Content-Length: {}\r\nX-Run: early\r\n", b.len())) + &b[..b.len() / 2]).as_bytes()).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    assert!(s.talk(&s.head("POST /api/stop?early", "")).starts_with("HTTP/1.1 204"));
    let t = Instant::now();
    c.write_all(&b.as_bytes()[b.len() / 2..]).unwrap();
    let mut a = String::new();
    c.read_to_string(&mut a).unwrap();
    assert!(a.starts_with("HTTP/1.1 200") && t.elapsed().as_secs() < 5, "{:?}", t.elapsed());
}

#[test]
fn a_run_can_be_asked_how_far_it_is() {
    let s = Server::start();
    let b = long_run().to_string();
    let mut c = s.open();
    c.write_all((s.head("POST /api", &format!("Content-Length: {}\r\nX-Run: far\r\n", b.len())) + &b).as_bytes()).unwrap();
    let ask = || -> Value {
        let a = s.talk(&s.head("GET /api/progress?far", ""));
        serde_json::from_str(a.split("\r\n\r\n").nth(1).unwrap()).unwrap_or(Value::Null)
    };
    // The first path of this map comes after some thousand samples at most.
    let t = Instant::now();
    let first = loop {
        let v = ask();
        if v["best"].is_f64() {
            break v;
        }
        assert!(t.elapsed().as_secs() < 30, "{v}");
        std::thread::sleep(Duration::from_millis(20));
    };
    std::thread::sleep(Duration::from_millis(500));
    let later = ask();
    assert!(later["samples"].as_u64() > first["samples"].as_u64() && later["best"].as_f64() <= first["best"].as_f64(), "{first} {later}");
    assert!(s.talk(&s.head("POST /api/progress?far", "Content-Length: 0\r\n")).starts_with("HTTP/1.1 405"));
    assert!(s.talk(&s.head("POST /api/stop?far", "")).starts_with("HTTP/1.1 204"));
    let mut a = String::new();
    c.read_to_string(&mut a).unwrap();
    assert!(a.starts_with("HTTP/1.1 200"));
    assert!(s.talk(&s.head("GET /api/progress?far", "")).starts_with("HTTP/1.1 204"));
}

/// Seconds of processor time that a process has used.
#[cfg(target_os = "linux")]
fn worked(pid: u32) -> f64 {
    let t = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap();
    let f: Vec<&str> = t.rsplit(')').next().unwrap().split_whitespace().collect();
    (f[11].parse::<f64>().unwrap() + f[12].parse::<f64>().unwrap()) / 100.0
}

#[test]
#[cfg(target_os = "linux")]
fn nobody_plans_for_a_client_that_has_gone() {
    let s = Server::start();
    let b = long_run().to_string();
    let mut c = s.open();
    c.write_all((s.head("POST /api", &format!("Content-Length: {}\r\n", b.len())) + &b).as_bytes()).unwrap();
    // The other tests share the processors, so how long it takes is no matter, only that it comes.
    let t = Instant::now();
    while worked(s.0.id()) < 0.3 {
        assert!(t.elapsed().as_secs() < 30, "the run did not begin");
        std::thread::sleep(Duration::from_millis(50));
    }
    drop(c);
    // It has stopped when a whole second passes with next to no work.
    let t = Instant::now();
    loop {
        let then = worked(s.0.id());
        std::thread::sleep(Duration::from_millis(1000));
        if worked(s.0.id()) - then < 0.1 {
            break;
        }
        assert!(t.elapsed().as_secs() < 20, "it goes on for nobody");
    }
}

#[test]
fn idle_connections_leave_word_and_room() {
    let s = Server::start();
    let idle: Vec<TcpStream> = (0..256).map(|_| s.open()).collect();
    std::thread::sleep(Duration::from_millis(200));
    let mut a = String::new();
    let _ = s.open().read_to_string(&mut a);
    assert!(a.starts_with("HTTP/1.1 503"), "{a}");
    drop(idle);
    std::thread::sleep(Duration::from_millis(300));
    assert!(s.talk(&s.head("GET /", "")).starts_with("HTTP/1.1 200"));
}
