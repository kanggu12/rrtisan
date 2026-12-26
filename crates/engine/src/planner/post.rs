//! Improvement of a finished path.
//!
//! `shortcut` leaves out corners from which one can see past the next one. `midpoint` also cuts corners that
//! remain, at the middle of their sides, a quarter, and so on (Kang et al., post triangular rewiring). `bisect`
//! continues in both directions until the cut is as wide as `epsilon` allows. `contact` is the exact method.

use super::Ctx;
use crate::math::Event;
use crate::rewire::taut::Rewirer;

pub fn improve(c: &mut Ctx, p: &[Event]) -> Vec<Event> {
    if c.set.post == "contact" {
        let mut r = Rewirer::new(&c.probe);
        r.watch = c.trace.is_some();
        // The limit of time is one of the search, but Stop ends this as well.
        let (go, samples, best) = (c.go, c.samples, c.best_cost);
        let more = || go(samples, best);
        r.go = Some(&more);
        let (mut q, mut out) = r.path(p);
        // A tight path can still have a corner that a longer straight line leaves out.
        while c.set.post_mode != "once" && more() {
            let (x, y) = r.path(&q);
            if c.w.path_cost(&x) >= c.w.path_cost(&q) * (1.0 - 1e-9) {
                break;
            }
            (q, out) = (x, y);
        }
        let seen = std::mem::take(&mut r.seen);
        steps(c, seen);
        c.note = if out.taut { "taut: every corner obeys the contact law".into() } else { "not taut: a corner could not be settled".into() };
        return q;
    }
    let cut = match c.set.post.as_str() {
        "midpoint" => Cut::First,
        "bisect" => Cut::Widest,
        _ => Cut::None,
    };
    let fine = c.set.post_mode == "fine";
    let again = c.set.post_mode != "once";
    let mut p = p.to_vec();
    // Every round shortens the path, by ever less; the limit only guards against rounding.
    for _ in 0..10_000 {
        let (q, dropped, added) = pass(c, &p, cut);
        if let Some(t) = &mut c.trace {
            t.now += 1;
            t.path(&q, c.w.path_cost(&q), crate::record::trace::STEP);
        }
        p = q;
        if !(again && (dropped || (fine && added))) || c.stopped() {
            break;
        }
    }
    p
}

/// Puts the states of a path that was pulled tight into the record, one moment each.
pub fn steps(c: &mut Ctx, seen: Vec<Vec<Event>>) {
    let w = c.w;
    if let Some(t) = &mut c.trace {
        for mut p in seen {
            if !w.moving {
                p.iter_mut().for_each(|e| e.t = 0.0);
            }
            t.now += 1;
            let cost = w.path_cost(&p);
            t.path(&p, cost, crate::record::trace::STEP);
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Cut {
    None,
    First,
    Widest,
}

/// Height of the triangle over the side from `a` to `c`.
fn height(a: Event, b: Event, c: Event) -> f64 {
    let base = (c.q - a.q).len();
    if base < 1e-12 { (b.q - a.q).len() } else { (b.q - a.q).cross(c.q - a.q).len() / base }
}

/// One walk along the path. Returns the new path, whether a corner was left out, and whether one was cut.
fn pass(c: &Ctx, p: &[Event], cut: Cut) -> (Vec<Event>, bool, bool) {
    let mut out = vec![p[0]];
    let (mut dropped, mut added) = (false, false);
    let mut b = 1;
    while b < p.len() {
        let a = out[out.len() - 1];
        // The farthest point in an unbroken row of visible ones.
        while b + 1 < p.len() && c.probe.free(a, p[b + 1]) {
            b += 1;
            dropped = true;
        }
        if b + 1 == p.len() {
            out.push(p[b]);
            break;
        }
        match corner(c, a, p[b], p[b + 1], cut) {
            Some((x, y)) => {
                out.extend([x, y]);
                added = true;
            }
            None => out.push(p[b]),
        }
        b += 1;
    }
    (out, dropped, added)
}

/// The two points between which the corner at `b` is cut off.
fn corner(c: &Ctx, a: Event, b: Event, d: Event, cut: Cut) -> Option<(Event, Event)> {
    if cut == Cut::None {
        return None;
    }
    let mut h = height(a, b, d);
    // Shares of the sides, counted from the corner: `lo` is free, `hi` is blocked.
    let (mut lo, mut hi) = (0.0, 1.0);
    let mut best = None;
    while h >= c.val.epsilon {
        let m = (lo + hi) / 2.0;
        let (x, y) = (b.lerp(a, m), b.lerp(d, m));
        if c.probe.free(x, y) {
            best = Some((x, y));
            if cut == Cut::First {
                break;
            }
            lo = m;
        } else {
            hi = m;
        }
        h /= 2.0;
    }
    best
}
