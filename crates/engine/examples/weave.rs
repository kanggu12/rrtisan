//! Trial: weaving alone, time to the best known cost.
use rrtisan_engine::map::scene::Scene;
use rrtisan_engine::map::world::{Probe, TOUCH, World};
use rrtisan_engine::math::ev;
use rrtisan_engine::rewire::taut::{Rewirer, chain_of, events};
use rrtisan_engine::rewire::weave::{Weaver, Yarn, cost, groups, name};

#[repr(C)]
struct Spec(i64, i64);
unsafe extern "C" {
    fn clock_gettime(id: i32, t: *mut Spec) -> i32;
}

/// Seconds that this thread has run.
fn cpu() -> f64 {
    let mut t = Spec(0, 0);
    unsafe { clock_gettime(3, &mut t) };
    t.0 as f64 + t.1 as f64 * 1e-9
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let limit: f64 = a[1].parse().unwrap();
    let runs: u64 = a[2].parse().unwrap();
    let known: serde_json::Value = serde_json::from_str(&std::fs::read_to_string("../../_work/apex/best.json").unwrap()).unwrap();
    let env = |k: &str, d: f64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    println!("{:22} {:>10} {:>8} {:>8}  {:>7} {:>7} {:>7}  {:>8} {:>8}", "map", "excess %", "med ms", "p90 ms", "@1", "@10", "@100", "tries/ms", "steps/try");
    for m in &a[3..] {
        let s: Scene = serde_json::from_str(&std::fs::read_to_string(format!("../../examples/{m}.rrtmap")).unwrap()).unwrap();
        let w = World::new(&s).unwrap();
        let yarn = Yarn::new(&w);
        let goal = known[m].as_f64().unwrap();
        let (dup, mut full_n, mut full_ms) = (0, 0, 0.0);
        let (mut whole_n, mut better_n) = (0, 0);
        let (mut hit, mut ex, mut tries, mut steps, mut ms) = (vec![], vec![], 0, 0, 0.0);
        for seed in 1..=runs {
            let probe = Probe::new(&w);
            let r = Rewirer::new(&probe);
            let mut full = Rewirer::new(&probe);
            let mut v = Weaver::new(&r, &yarn);
            v.wide = env("WIDE", 4.0) as usize;
            v.look = env("LOOK", 5.0) as usize;
            v.near = env("NEAR", 0.7);
            // The time of this thread alone: others on the machine do not count.
            let t0 = cpu();
            let now = || (cpu() - t0) * 1e3;
            let time = if w.moving { w.goal.t } else { (w.goal.q - w.start.q).len() };
            let line = chain_of(&[ev(w.start.q, 0.0), ev(w.goal.q, time)]);
            let out = |c: f64| if w.moving { c } else { (2.0 * time * c).sqrt() };
            let (mut best, mut bc) = (line.clone(), f64::INFINITY);
            let mut at = f64::INFINITY;
            
            let budget = env("BUDGET", 200.0) as usize;
            let (mut span, mut at_group) = (1usize, 0usize);
            // From nothing first, then stretch by stretch.
            let mut first = 0;
            let floor = cost(&line);
            let mut known_windows = std::collections::HashSet::new();
            while now() < limit {
                let mut x;
                let mut most = bc * (1.0 - 1e-9);
                let mut steps = budget;
                if bc.is_infinite() {
                    x = line.clone();
                    // The limit rises until something is found below it.
                    let k = first % 12;
                    most = floor * (1.0 + env("RISE", 0.02) * (1u64 << k) as f64);
                    steps = (env("FIRST", 60.0) as usize) << (first / 12);
                    first += 1;
                } else {
                    let g = groups(&best);
                    if at_group + span >= g.len() {
                        (span, at_group) = (span + 1, 0);
                        if span >= g.len() {
                            break;
                        }
                    }
                    x = best.clone();
                    let (i, j) = (g[at_group], g[at_group + span]);
                    x.drain(i..j);
                    at_group += 1;
                    // What was looked through once with the same neighbors has nothing better to give now.
                    let id = name(&best[i.saturating_sub(4)..(j + 4).min(best.len())]) ^ ((i.min(4) * 64 + j - i) as u64).wrapping_mul(0x9e3779b97f4a7c15);
                    if !known_windows.insert(id) {
                        continue;
                    }
                }
                let (found, _) = v.explore(&x, most, steps);
                let Some(mut x) = found else { continue };
                let t1 = now();
                full.newton(&mut x, 12);
                full_n += 1;
                full_ms += now() - t1;
                let (p, c) = (events(&x), cost(&x));
                if c < bc * (1.0 - 1e-9) && w.path_free(&p, -TOUCH) && p.windows(2).all(|s| w.reachable(s[0], s[1])) {
                    v.tally.better += 1;
                    (best, bc) = (x.clone(), c);
                    (span, at_group) = (1, 0);
                    if at.is_infinite() && out(bc) <= goal * (1.0 + 1e-6) {
                        at = now();
                        break;
                    }
                }
            }
            if std::env::var("SHOW").is_ok() && seed == 1 {
                let show = |n: &str, x: &rrtisan_engine::rewire::taut::Chain| {
                    println!("  {n} {:.6}", out(cost(x)));
                    for c in x {
                        println!("     {:3}/{:<3} {:9.4} {:9.4} {:9.4}  t {:8.4}", c.body as isize, c.edge as isize, c.y.q.x, c.y.q.y, c.y.q.z, c.y.t);
                    }
                };
                show("found", &best);
                let p: Vec<Vec<f64>> = serde_json::from_str(&std::fs::read_to_string(format!("/tmp/claude-0/s/942796413616/scratchpad/opt-{m}.json")).unwrap()).unwrap();
                let mut t = 0.0;
                let mut e: Vec<_> = p.iter().map(|q| ev(rrtisan_engine::math::v3(q[0], q[1], q[2]), q[3])).collect();
                if !w.moving {
                    for k in 1..e.len() {
                        t += (e[k].q - e[k - 1].q).len();
                        e[k].t = t;
                    }
                    e.iter_mut().for_each(|e| e.t *= time / t);
                }
                let mut o = chain_of(&e);
                full.rewire(&mut o, true);
                show("best", &o);
                let goal = cost(&o);
                let g = groups(&o);
                for span in 1..g.len() {
                    for k in 0..g.len() - span {
                        let mut x = o.clone();
                        x.drain(g[k]..g[k + span]);
                        let (steps, t) = (v.tally.steps, now());
                        let (f, done) = v.explore(&x, goal * 1.0001, env("MOST", 2000.0) as usize);
                        println!(
                            "   out {} back {} all {done} in {} steps {:.2} ms",
                            o[g[k]..g[k + span]].iter().map(|c| format!("{}/{}", c.body, c.edge)).collect::<Vec<_>>().join(" "),
                            f.is_some_and(|f| cost(&f) < goal * (1.0 + 1e-7)),
                            v.tally.steps - steps,
                            now() - t
                        );
                    }
                }
            }
            hit.push(at);
            ex.push((out(bc) / goal - 1.0) * 100.0);
            tries += v.tally.tries;
            steps += v.tally.steps;
            whole_n += v.tally.whole;
            better_n += v.tally.better;
            ms += now();
        }
        hit.sort_by(f64::total_cmp);
        ex.sort_by(f64::total_cmp);
        let share = |t: f64| 100 * hit.iter().filter(|h| **h <= t).count() / hit.len();
        println!("{m:22} {:10.4} {:8.2} {:8.2}  {:7} {:7} {:7}  {:8.1} {:8.1}", ex[ex.len() / 2], hit[hit.len() / 2], hit[(hit.len() * 9 / 10).min(hit.len() - 1)], share(1.0), share(10.0), share(100.0), tries as f64 / ms, steps as f64 / tries as f64);
        if std::env::var("MORE").is_ok() { println!("   whole {whole_n} better {better_n} full {full_n} in {full_ms:.1} of {ms:.0} ms, dup {dup}"); }
    }
}
