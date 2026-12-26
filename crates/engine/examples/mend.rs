//! Trial: what different ways of mending make of the first paths of RRT-Connect. mend COUNT maps...
use rrtisan_engine::map::{scene::Scene, world::{Probe, TOUCH, World}};
use rrtisan_engine::planner::{Settings, apex_rrt};
use rrtisan_engine::math::Rng;
use rrtisan_engine::rewire::{taut::{Chain, Rewirer, chain_of, events}, weave::{Weaver, Yarn, cost}};
use std::time::Instant;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let known: serde_json::Value = serde_json::from_str(&std::fs::read_to_string("/root/claude-workspace/4-personal/rrtisan/_work/apex/best.json").unwrap()).unwrap();
    println!("{:14} {:>8} | {:>9} {:>7} {:>5} | per way: median excess %, best excess %, ms each, share free", "map", "", "", "", "");
    for m in &a[1..] {
        let s: Scene = serde_json::from_str(&std::fs::read_to_string(format!("/root/claude-workspace/4-personal/rrtisan/examples/{m}.rrtmap")).unwrap()).unwrap();
        let w = World::new(&s).unwrap();
        let yarn = Yarn::new(&w);
        let goal = known[m].as_f64().unwrap();
        let time = if w.moving { w.goal.t } else { w.floor_length() };
        let set = Settings { samples: 200000, ..Settings::default() };
        let paths = apex_rrt::candidates(&w, &set, a[0].parse().unwrap()).unwrap();
        print!("{m:22} {:3}", paths.len());
        let level = |x: &mut Chain| { let k = time / x[x.len() - 1].y.t; if !w.moving { x.iter_mut().for_each(|c| c.y.t *= k) } };
        for way in 0..5 {
            let (mut ex, mut ms, mut free, mut fine) = (vec![], 0.0, 0, 0);
            for p in &paths {
                let probe = Probe::new(&w);
                let mut r = Rewirer::new(&probe);
                let mut q = p.first.clone();
                if !w.moving {
                    q.dedup_by(|b, a| (b.q - a.q).len2() < 1e-24);
                    let mut t = 0.0;
                    for k in 0..q.len() { if k > 0 { t += (q[k].q - q[k - 1].q).len(); } q[k].t = t; }
                }
                let mut x = chain_of(&q);
                let t0 = Instant::now();
                match way {
                    0 => { r.contract(&mut x, 1, 0.0, true); }
                    1 => { r.rewire(&mut x, true); }
                    _ => {
                        if way == 2 { r.corners(&mut x); } else { r.contract(&mut x, 1, 0.0, true); }
                        level(&mut x);
                        let mut v = Weaver::new(&r, &yarn);
                                                if way == 4 { if let Some(y) = v.follow(&x, 60, &mut Rng::new(1)) { x = y; fine += 1; } } else if let (Some(y), _) = v.explore(&x, f64::INFINITY, 30, &mut Rng::new(1)) { x = y; fine += 1; }
                        else if way > 2 { }
                    }
                }
                ms += t0.elapsed().as_secs_f64() * 1e3;
                let e = events(&x);
                if w.path_free(&e, -TOUCH) && e.windows(2).all(|s| w.reachable(s[0], s[1])) {
                    free += 1;
                    ex.push((w.path_cost(&e) / goal - 1.0) * 100.0);
                } else { ex.push(f64::INFINITY); }
                let _ = cost(&x);
            }
            ex.sort_by(f64::total_cmp);
            print!(" | {:7.2} {:7.3} {:5.2} {:3}", ex[ex.len() / 2], ex[0], ms / paths.len() as f64, if way > 1 { fine } else { free } * 100 / paths.len());
        }
        println!();
    }
}
