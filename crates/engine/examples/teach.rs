//! Trial: how often is the way around that comes first the right one? teach FIRST MAPS [OUT.bin]
use rrtisan_engine::map::{random::random, world::{Probe, World}};
use rrtisan_engine::math::{Rng, ev};
use rrtisan_engine::planner::{Settings, apex_rrt, run};
use rrtisan_engine::rewire::exact::each;
use rrtisan_engine::rewire::{taut::{Rewirer, chain_of}, weave::{LOOK, Look, Weaver, Yarn, cost, groups}};

fn map(k: u64) -> (&'static str, usize, f64) {
    let m = [0.0, 0.2, 0.4, 0.6][(k / 7 % 4) as usize];
    let n = (k / 28 % 5) as usize;
    match k % 5 { 0 | 1 => ("city", 24 + 14 * n, m), 2 => ("city", 40 + 20 * n, 0.5), 3 => ("forest", 60 + 30 * n, 0.0), _ => ("forest", 40 + 20 * n, 0.0) }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (first, maps): (u64, u64) = (a[0].parse().unwrap(), a[1].parse().unwrap());
    let seeds: Vec<u64> = (first..first + maps).collect();
    let all = each(&seeds, 8, |&s| {
        let mut out: Vec<(Vec<Look>, Vec<f64>, usize)> = Vec::new();
        let (kind, count, moving) = map(s);
        let Ok(scene) = random(kind, s, count, moving) else { return (out, 0, 0) };
        let Ok(w) = World::new(&scene) else { return (out, 0, 0) };
        let set = Settings { planner: apex_rrt::ID.into(), seed: s, samples: 2000, ..Settings::default() };
        let Ok((r, _)) = run(&scene, &w, &set, false, &|| 0.0, &|_, _| true) else { return (out, 0, 0) };
        if r.path.len() < 3 { return (out, 0, 0) }
        let mut p = r.path.clone();
        let time = if w.moving { w.goal.t } else { w.floor_length() };
        if !w.moving {
            let mut t = 0.0;
            for k in 1..p.len() { t += (p[k].q - p[k - 1].q).len(); p[k].t = t; }
            p.iter_mut().for_each(|e| e.t *= time / t);
        }
        let probe = Probe::new(&w);
        let mut full = Rewirer::new(&probe);
        let r = Rewirer::new(&probe);
        let mut best = chain_of(&p);
        full.contract(&mut best, 1, 0.0, true);
        let yarn = Yarn::new(&w);
        let mut v = Weaver::new(&r, &yarn);
        v.place_on(&mut best);
        for c in &mut best { c.from = c.y.t; }
        let line = chain_of(&[ev(w.start.q, 0.0), ev(w.goal.q, time)]);
        let mut rng = Rng::new(s);
        let (mut good, mut tries) = (0, 0);
        for k in 0..24 {
            v.dress(&mut rng);
            v.look = 8;
            let x = if k % 4 == 0 { let mut l = line.clone(); l[1].from = time; l } else {
                let g = groups(&best);
                let n = (1 + rng.below(6)).min(g.len() - 1);
                let i = rng.below(g.len() - n);
                let mut y = best.clone();
                y.drain(g[i]..g[i + n]);
                y
            };
            tries += 1;
            let limit = cost(&best) * (1.0 + 0.3 * rng.unit() * rng.unit());
            let had = out.len();
            if v.teach(&best, &x, limit, &mut rng, |l, c, p| out.push((l.to_vec(), c.to_vec(), p))) { good += 1; } else { out.truncate(had); }
        }
        (out, good, tries)
    });
    let (mut n, mut top, mut two, mut free, mut len) = (0, 0, 0, 0, 0);
    let mut file = format!("{{\"look\":{LOOK}}}\n").into_bytes();
    for (l, c, p) in all.iter().flat_map(|a| &a.0) {
        let rank = c.iter().filter(|v| **v < c[*p]).count();
        n += 1; len += l.len();
        top += (rank == 0) as usize; two += (rank < 2) as usize;
        // The same order, but ways that hit nothing at once come first.
        let key = |k: usize| (l[k].sees[3] > 0.0, c[k]);
        free += ((0..l.len()).filter(|&k| key(k) < key(*p)).count() == 0) as usize;
        file.extend((l.len() as f32).to_le_bytes()); file.extend((*p as f32).to_le_bytes());
        for k in l { k.sees.iter().for_each(|v| file.extend(v.to_le_bytes())); }
    }
    println!("{n} choices of {:.1} each from {} maps, {} of {} followed to the end", len as f64 / n as f64, all.iter().filter(|a| a.2 > 0).count(), all.iter().map(|a| a.1).sum::<usize>(), all.iter().map(|a| a.2).sum::<usize>());
    println!("cheapest first: right {:.1} %, among the first two {:.1} %; free ones first {:.1} %", top as f64 * 100.0 / n as f64, two as f64 * 100.0 / n as f64, free as f64 * 100.0 / n as f64);
    if let Some(o) = a.get(2) { std::fs::write(o, file).unwrap(); }
}
