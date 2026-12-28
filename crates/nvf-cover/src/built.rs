//! Things put together out of sheets and boards (a shack, a shelf, a door barricade): their
//! parts, found in the collision mesh itself [design]. What hangs together and is flat is one
//! part; a mesh that is all one is taken apart along its flat faces. What lies on a bigger
//! part and wholly within it (a batten, a strip) belongs to it.

use crate::geom::{add, cross, dot, len, scale, sub, unit, Frame, Soup, V2, V3};
use std::collections::HashMap;

/// A flat part: its triangles, in a frame whose n is across it and whose origin is its
/// middle.
#[derive(Debug, Clone)]
pub struct Slab {
    pub frame: Frame,
    pub tris: Vec<u32>,
    /// Its extents in the frame.
    pub size: V3,
    /// The material most of it has.
    pub tag: u32,
}

/// Parts of one object at most, the biggest first [design].
const MOST: usize = 400;

/// The parts of a mesh; `unit`: one of the world's units in the mesh's own.
pub fn slabs(soup: &Soup, one: f32) -> Vec<Slab> {
    let mut out: Vec<Slab> = Vec::new();
    for c in soup.connected() {
        let Some(whole) = slab(soup, c) else { continue };
        let [a, b, thick] = whole.size;
        let narrow = a.min(b);
        // A sheet or a board by its thickness, a post by its two short sides, or something
        // thicker that is still far wider.
        if thick <= 14.0 * one || narrow.max(thick) <= 30.0 * one || (thick <= 30.0 * one && thick <= narrow * 0.3) {
            out.push(whole);
        } else {
            out.extend(faces(soup, &whole.tris, 4.0 * one));
        }
    }
    let small = 90.0 * one * one;
    out.retain(|s| s.size[0] * s.size[1] >= small);
    out.sort_by(|a, b| (b.size[0] * b.size[1]).total_cmp(&(a.size[0] * a.size[1])));
    out.truncate(MOST * 2);
    // What lies on a bigger one, within it, goes with it.
    let mut kept: Vec<Slab> = Vec::new();
    for s in out {
        let on = kept.iter_mut().find(|k| {
            dot(k.frame.n, s.frame.n).abs() > 0.96 && {
                let l = k.frame.local(s.frame.origin);
                let near = (0..2).all(|i| l[i].abs() <= k.size[i] * 0.5) && l[2].abs() <= (k.size[2] + s.size[2]) * 0.5 + 3.0 * one;
                near && s.tris.iter().flat_map(|&t| soup.tris[t as usize]).all(|i| {
                    let l = k.frame.local(soup.pos(i));
                    (0..2).all(|a| l[a].abs() <= k.size[a] * 0.5 + 3.0 * one)
                })
            }
        });
        match on {
            Some(k) => k.tris.extend(s.tris),
            None => kept.push(s),
        }
    }
    kept.truncate(MOST);
    // With what came to them measured again.
    kept.into_iter().filter_map(|k| in_frame(soup, k.tris, k.frame)).collect()
}

fn normal(soup: &Soup, t: u32) -> Option<(V3, f32)> {
    let [a, b, c] = soup.tris[t as usize].map(|i| soup.pos(i));
    let g = cross(sub(b, a), sub(c, a));
    let area = len(g) * 0.5;
    (area > 1e-3).then(|| (scale(g, 0.5 / area), area))
}

/// Triangles as one part, across the way most of their surface faces.
fn slab(soup: &Soup, tris: Vec<u32>) -> Option<Slab> {
    let mut by: Vec<(V3, f32)> = tris.iter().filter_map(|&t| normal(soup, t)).collect();
    by.sort_by(|a, b| b.1.total_cmp(&a.1));
    let of = |n: V3| {
        let mut sum = [0.0; 3];
        for (m, a) in &by {
            let d = dot(*m, n);
            if d.abs() > 0.94 {
                sum = add(sum, scale(*m, a * d.signum()));
            }
        }
        sum
    };
    let n = by.iter().take(24).map(|b| of(b.0)).max_by(|a, b| len(*a).total_cmp(&len(*b))).and_then(unit)?;
    // The box that lies closest about it, seen across.
    let helper = if n[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0] };
    let first = Frame::facing([0.0; 3], n, helper)?;
    let pts: Vec<V2> = tris.iter().flat_map(|&t| soup.tris[t as usize]).map(|i| first.local(soup.pos(i))).map(|l| [l[0], l[1]]).collect();
    let hull = crate::geom::hull(pts);
    let mut best: Option<(f32, f32)> = None;
    for k in 0..45 {
        let a = (k as f32 * 2.0).to_radians();
        let (s, c) = a.sin_cos();
        let (mut lo, mut hi) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
        for p in &hull {
            for (i, v) in [p[0] * c + p[1] * s, p[1] * c - p[0] * s].into_iter().enumerate() {
                (lo[i], hi[i]) = (lo[i].min(v), hi[i].max(v));
            }
        }
        let area = (hi[0] - lo[0]) * (hi[1] - lo[1]);
        if best.is_none_or(|b| area < b.0 * 0.999) {
            best = Some((area, a));
        }
    }
    let (s, c) = best?.1.sin_cos();
    let frame = Frame::facing([0.0; 3], n, first.dir([-s, c, 0.0]))?;
    in_frame(soup, tris, frame)
}

/// Triangles as one part in a frame of these directions.
fn in_frame(soup: &Soup, tris: Vec<u32>, frame: Frame) -> Option<Slab> {
    let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    let mut by: HashMap<u32, f32> = HashMap::new();
    for &t in &tris {
        for i in soup.tris[t as usize] {
            let l = frame.local(soup.pos(i));
            for k in 0..3 {
                (lo[k], hi[k]) = (lo[k].min(l[k]), hi[k].max(l[k]));
            }
        }
        *by.entry(soup.tags[t as usize]).or_default() += normal(soup, t).map_or(0.0, |n| n.1);
    }
    let size = sub(hi, lo);
    if !size.iter().all(|v| v.is_finite()) || size[0] < 1e-2 || size[1] < 1e-2 {
        return None;
    }
    let tag = by.into_iter().max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)))?.0;
    let origin = frame.world(scale(add(lo, hi), 0.5));
    Some(Slab { frame: Frame { origin, ..frame }, tris, size, tag })
}

/// One mesh taken apart along its flat faces: from its biggest triangle on, all that hangs
/// on to it and lies within `off` of its plane.
fn faces(soup: &Soup, tris: &[u32], off: f32) -> Vec<Slab> {
    let mut at: HashMap<[i32; 3], Vec<usize>> = HashMap::new();
    let key = |i: u32| soup.pos(i).map(|v| (v * 20.0).round() as i32);
    for (k, &t) in tris.iter().enumerate() {
        for i in soup.tris[t as usize] {
            at.entry(key(i)).or_default().push(k);
        }
    }
    let mut order: Vec<(usize, V3, f32)> = tris.iter().enumerate().filter_map(|(k, &t)| normal(soup, t).map(|n| (k, n.0, n.1))).collect();
    order.sort_by(|a, b| b.2.total_cmp(&a.2));
    let mut taken = vec![false; tris.len()];
    let mut out = Vec::new();
    for (k, n, _) in order {
        if taken[k] {
            continue;
        }
        let p = soup.pos(soup.tris[tris[k] as usize][0]);
        taken[k] = true;
        let (mut part, mut i) = (vec![k], 0);
        while i < part.len() {
            for c in soup.tris[tris[part[i]] as usize] {
                for &o in at.get(&key(c)).into_iter().flatten() {
                    if !taken[o] && soup.tris[tris[o] as usize].iter().all(|&v| dot(sub(soup.pos(v), p), n).abs() <= off) {
                        taken[o] = true;
                        part.push(o);
                    }
                }
            }
            i += 1;
        }
        out.extend(slab(soup, part.into_iter().map(|k| tris[k]).collect()));
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::geom::box_mesh;

    /// Boxes as one mesh: middle, half its extents, a turn about z in degrees, material.
    pub(crate) fn boxes(of: &[(V3, V3, f32, u32)]) -> Soup {
        let (mut v, mut t, mut m) = (Vec::new(), Vec::new(), Vec::new());
        for (at, half, turn, tag) in of {
            let (bv, bt) = box_mesh(*half);
            let (s, c) = turn.to_radians().sin_cos();
            let from = v.len() as u32;
            v.extend(bv.iter().map(|p| add(*at, [p[0] * c - p[1] * s, p[0] * s + p[1] * c, p[2]])));
            t.extend(bt.iter().map(|x| x.map(|i| i + from)));
            m.extend(std::iter::repeat_n(*tag, bt.len()));
        }
        Soup::positions(&v, &t, m)
    }

    #[test]
    fn boards_and_sheets_are_parts_and_a_batten_belongs_to_its_sheet() {
        let s = boxes(&[
            ([0.0, 0.0, 60.0], [100.0, 1.0, 60.0], 0.0, 17),
            // Nailed on it.
            ([0.0, 2.0, 60.0], [90.0, 1.0, 4.0], 0.0, 9),
            // A post at its end, and a sheet that stands turned.
            ([110.0, 0.0, 60.0], [5.0, 5.0, 60.0], 0.0, 9),
            ([0.0, 100.0, 60.0], [80.0, 1.0, 50.0], 33.0, 17),
        ]);
        let p = slabs(&s, 1.0);
        assert_eq!(p.len(), 3, "{p:?}");
        assert_eq!((p[0].tris.len(), p[0].tag), (24, 17));
        assert!((p[0].size[0].max(p[0].size[1]) - 200.0).abs() < 0.1 && p[0].size[2] < 4.1, "{:?}", p[0].size);
        // The box about the turned one is its own, not the world's.
        assert!((p[1].size[0].max(p[1].size[1]) - 160.0).abs() < 1.0 && p[1].size[2] < 2.1, "{:?}", p[1].size);
        assert_eq!(p[2].tag, 9);
        // At twice the size half the units are as much.
        let mut half = s.clone();
        half.verts.iter_mut().for_each(|v| *v *= 0.5);
        assert_eq!(slabs(&half, 0.5).len(), 3);
    }

    #[test]
    fn one_big_box_comes_apart_by_its_faces() {
        let p = slabs(&boxes(&[([0.0; 3], [200.0, 80.0, 60.0], 20.0, 17)]), 1.0);
        assert_eq!(p.len(), 6);
        assert!(p.iter().all(|s| s.size[2] < 0.1 && s.tris.len() == 2));
        assert!(slabs(&Soup::default(), 1.0).is_empty());
    }
}
