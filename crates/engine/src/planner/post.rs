//! Improvement of a finished path.
//!
//! `shortcut` leaves out corners from which one can see past the next one. `midpoint` also cuts corners that
//! remain, at the middle of their sides, a quarter, and so on (Kang et al., post triangular rewiring). `bisect`
//! continues in both directions until the cut is as wide as `epsilon` allows. `contact` is the exact method.

use super::{Ctx, apex_rrt};
use crate::map::world::MARGIN;
use crate::math::Event;
use crate::rewire::swing::Swinger;
use crate::rewire::taut::Rewirer;

pub fn improve(c: &mut Ctx, p: &[Event]) -> Vec<Event> {
    if c.set.post == "contact"
        && let Some(turn) = c.turn
    {
        // Tight first and then with arcs in place of its corners, and with arcs all the way.
        let mut x = apex_rrt::timed(c, p);
        // The limit of time is one of the search, but Stop ends this as well.
        let more = || (c.go)(c.samples, c.best_cost);
        let mut r = Rewirer::new(&c.probe);
        r.go = Some(&more);
        r.rewire(&mut x, true);
        let mut s = Swinger::new(&c.probe, turn, &more);
        let (tight, near) = (s.chain(&x), s.refine(p));
        c.note = "tight, with an arc at every corner".into();
        // Some ways have room for arcs only as long as they are not pulled tight without them.
        return tight.filter(|t| t.1 <= near.1).unwrap_or(near).0;
    }
    if c.set.post == "contact" {
        let mut r = Rewirer::new(&c.probe);
        r.watch = c.trace.is_some();
        // The same here.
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
            t.path(&q, c.turn.map_or_else(|| c.w.path_cost(&q), |t| t.cost(c.w, &q)), crate::record::trace::STEP);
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
    let (w, turn) = (c.w, c.turn);
    if let Some(t) = &mut c.trace {
        for mut p in seen {
            if !w.moving {
                p.iter_mut().for_each(|e| e.t = 0.0);
            }
            t.now += 1;
            // Pulling tight comes first, and only then it is known whether the arcs have room.
            let cost = turn.filter(|t| t.has_room(&p)).map_or_else(|| w.path_cost(&p), |t| t.cost(w, &p));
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

/// Whether the vehicle can fly a piece of a path with the arcs at its corners, the first and the last point aside. True for one that
/// turns on the spot.
fn flies(c: &Ctx, p: impl Iterator<Item = Event>) -> bool {
    c.turn.is_none_or(|t| t.free(c.w, &p.collect::<Vec<_>>(), MARGIN))
}

/// The last points of what there is of the new path. Two before a new corner are enough: the arc at the first of them stays as it is,
/// and the side after it is looked at with the arcs at both of its ends.
fn tail(out: &[Event], n: usize) -> impl Iterator<Item = Event> + '_ {
    out[out.len().saturating_sub(n)..].iter().copied()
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
        while b + 1 < p.len() && c.probe.free(a, p[b + 1]) && flies(c, tail(&out, 3).chain(p[b + 1..].iter().copied().take(3))) {
            b += 1;
            dropped = true;
        }
        if b + 1 == p.len() {
            out.push(p[b]);
            break;
        }
        match corner(c, &out, p[b], &p[b + 1..], cut) {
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
fn corner(c: &Ctx, before: &[Event], b: Event, after: &[Event], cut: Cut) -> Option<(Event, Event)> {
    if cut == Cut::None {
        return None;
    }
    let (a, d) = (*before.last()?, *after.first()?);
    // Both new corners have to be flown, and those beside them have less room than before.
    let room = |x: Event, y: Event| flies(c, tail(before, 3).chain([x, y]).chain(after.iter().copied().take(3)));
    let mut h = height(a, b, d);
    // Shares of the sides, counted from the corner: `lo` is free, `hi` is blocked.
    let (mut lo, mut hi) = (0.0, 1.0);
    let mut best = None;
    while h >= c.val.epsilon {
        let m = (lo + hi) / 2.0;
        let (x, y) = (b.lerp(a, m), b.lerp(d, m));
        if c.probe.free(x, y) && room(x, y) {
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
