//! Obstacles from a picture: dark areas become polygons.

use crate::geometry::polygon::{P2, Region, enclosed};
use crate::map::scene::MAX_OBSTACLES;

/// Outlines of the pixels darker than `level`, simplified until no corner is off by more than `tol` pixels. The
/// picture has its first row at the top; the result has the height running upwards.
pub fn trace(w: usize, h: usize, gray: &[u8], level: u8, tol: f64) -> Result<Vec<Region>, String> {
    if w == 0 || h == 0 || gray.len() < w * h {
        return Ok(Vec::new());
    }
    let dark = |x: i64, y: i64| x >= 0 && y >= 0 && x < w as i64 && y < h as i64 && gray[y as usize * w + x as usize] < level;
    // Every side between a dark and a light pixel is walked once, with the dark one to the left.
    let mut next: std::collections::BTreeMap<(i64, i64), Vec<(i64, i64)>> = Default::default();
    for y in 0..h as i64 {
        for x in 0..w as i64 {
            if !dark(x, y) {
                continue;
            }
            // Corners in picture coordinates; seen with the height upwards the walk is counterclockwise.
            for (light, a, b) in [
                (!dark(x, y + 1), (x, y + 1), (x + 1, y + 1)),
                (!dark(x + 1, y), (x + 1, y + 1), (x + 1, y)),
                (!dark(x, y - 1), (x + 1, y), (x, y)),
                (!dark(x - 1, y), (x, y), (x, y + 1)),
            ] {
                if light {
                    next.entry(a).or_default().push(b);
                }
            }
        }
    }
    let mut rings: Vec<Vec<(i64, i64)>> = Vec::new();
    while let Some((&start, _)) = next.first_key_value() {
        let mut ring = vec![start];
        let mut at = start;
        let mut from = (0, 0);
        while let Some(list) = next.get_mut(&at) {
            // Where two dark pixels touch at a corner only, turn left: they stay two obstacles.
            let k = if list.len() > 1 {
                let left = |b: &(i64, i64)| -> i64 { from.0 * (at.1 - b.1) - from.1 * (b.0 - at.0) };
                (0..list.len()).max_by_key(|&i| left(&list[i])).unwrap_or(0)
            } else {
                0
            };
            let b = list.swap_remove(k);
            if list.is_empty() {
                next.remove(&at);
            }
            from = (b.0 - at.0, at.1 - b.1);
            at = b;
            if at == start {
                break;
            }
            ring.push(at);
        }
        rings.push(ring);
    }
    let up = |p: &(i64, i64)| -> P2 { [p.0 as f64, h as f64 - p.1 as f64] };
    // The rings run around the dark areas counterclockwise and around the light ones within them clockwise, so a block that
    // stands free in a yard counts again. This also sorts out what simplification has made overlap.
    let all: Vec<Vec<P2>> = rings.iter().map(|r| simplify(&r.iter().map(up).collect::<Vec<_>>(), tol)).filter(|p| p.len() > 2).collect();
    // Noise has a ring around every speck, and to sort them out would take long. No map could hold them.
    if all.len() > 2 * MAX_OBSTACLES {
        return Err(format!("the picture has {} outlines, more than a map can hold; a larger tolerance or a smoother picture has fewer", all.len()));
    }
    let mut out = enclosed(&all);
    out.retain(|r| crate::geometry::polygon::area(&r.outer) > tol * tol);
    Ok(out)
}

/// Douglas and Peucker on a closed ring, cut at its two corners that are farthest apart.
fn simplify(p: &[P2], tol: f64) -> Vec<P2> {
    let d2 = |a: P2, b: P2| (a[0] - b[0]) * (a[0] - b[0]) + (a[1] - b[1]) * (a[1] - b[1]);
    let far = |a: P2| (0..p.len()).max_by(|&i, &j| d2(p[i], a).total_cmp(&d2(p[j], a)).then(j.cmp(&i))).unwrap_or(0);
    let i = far(p[0]);
    let j = far(p[i]);
    let (i, j) = (i.min(j), i.max(j));
    if i == j {
        return Vec::new();
    }
    let mut keep = vec![false; p.len()];
    (keep[i], keep[j]) = (true, true);
    let n = p.len();
    let mut todo = vec![(i, j), (j, i + n)];
    while let Some((a, b)) = todo.pop() {
        let (pa, pb) = (p[a % n], p[b % n]);
        let l = d2(pa, pb).sqrt();
        let mut best = (tol, 0);
        for k in a + 1..b {
            let q = p[k % n];
            let d = if l > 0.0 { crate::geometry::polygon::turn(pa, pb, q).abs() / l } else { d2(pa, q).sqrt() };
            if d > best.0 {
                best = (d, k);
            }
        }
        if best.1 != 0 {
            keep[best.1 % n] = true;
            todo.extend([(a, best.1), (best.1, b)]);
        }
    }
    (0..n).filter(|&k| keep[k]).map(|k| p[k]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_stands_free_within_a_wall_is_there() {
        // A wall around the picture, a block in the room, and a yard with a well in the block.
        let (w, h) = (40usize, 30usize);
        let within = |x: usize, y: usize, d: usize| (d..w - d).contains(&x) && (d..h - d).contains(&y);
        let dark = |x: usize, y: usize| !within(x, y, 2) || (within(x, y, 6) && !within(x, y, 9)) || within(x, y, 13);
        let g: Vec<u8> = (0..w * h).map(|i| if dark(i % w, i / w) { 0 } else { 255 }).collect();
        let r = trace(w, h, &g, 128, 1.0).unwrap();
        assert_eq!((r.len(), r.iter().filter(|r| r.holes.len() == 1).count()), (3, 2));
        for (x, y) in (0..w * h).map(|i| (i % w, i / w)) {
            let p = [x as f64 + 0.5, (h - y) as f64 - 0.5];
            assert_eq!(r.iter().filter(|r| r.contains(p)).count(), dark(x, y) as usize, "{p:?}");
        }
    }

    #[test]
    fn a_frame_and_a_disc() {
        let (w, h) = (80usize, 60usize);
        let mut g = vec![255u8; w * h];
        for y in 0..h {
            for x in 0..w {
                let frame = (5..30).contains(&x) && (5..40).contains(&y) && !((12..22).contains(&x) && (12..30).contains(&y));
                let disc = (x as f64 - 55.0).powi(2) + (y as f64 - 30.0).powi(2) < 15.0 * 15.0;
                if frame || disc {
                    g[y * w + x] = 0;
                }
            }
        }
        let mut r = trace(w, h, &g, 128, 0.8).unwrap();
        r.sort_by(|a, b| a.outer[0][0].total_cmp(&b.outer[0][0]));
        assert_eq!((r.len(), r[0].holes.len(), r[0].outer.len(), r[0].holes[0].len()), (2, 1, 4, 4));
        // The first row is at the top.
        assert!(r[0].contains([6.0, 60.0 - 6.0]) && !r[0].contains([15.0, 60.0 - 15.0]));
        let a = crate::geometry::polygon::area(&r[1].outer);
        assert!((a - std::f64::consts::PI * 225.0).abs() < 40.0 && r[1].outer.len() < 24, "{a} {}", r[1].outer.len());
    }
}
