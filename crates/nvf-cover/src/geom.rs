//! Cutting openings into triangle meshes: a convex prism is taken out of a mesh and the
//! inside walls of the opening are put in, in the mesh's own texture.
//!
//! Everything here works on [`Soup`]s, triangles over vertices of any number of floats, the
//! first three the position. The renderer's vertices and the collision's go through the same
//! code, so what is seen and what stops a shot open at the same place.
//!
//! The method [design]: a triangle less a convex prism is found by clipping it against the
//! prism's sides one after the other (each outside part is kept, what is left at the end is
//! the part taken out). The inside wall along a side is found from the two lines at the
//! side's ends: where each goes into and out of the mesh, a wall stands between.

pub type V3 = [f32; 3];
pub type V2 = [f32; 2];

pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn scale(a: V3, s: f32) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
pub fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn len(a: V3) -> f32 {
    dot(a, a).sqrt()
}
pub fn unit(a: V3) -> Option<V3> {
    let l = len(a);
    (l.is_finite() && l > 1e-9).then(|| scale(a, 1.0 / l))
}

/// A flat frame on a surface: `u` and `v` along it, `n` out of it (u × v = n).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub origin: V3,
    pub u: V3,
    pub v: V3,
    pub n: V3,
}

impl Frame {
    /// The frame at `origin` whose `n` is `n`; `v` leans towards `up` where it can.
    pub fn facing(origin: V3, n: V3, up: V3) -> Option<Frame> {
        let n = unit(n)?;
        let u = unit(cross(up, n)).or_else(|| unit(cross([1.0, 0.0, 0.0], n))).or_else(|| unit(cross([0.0, 1.0, 0.0], n)))?;
        Some(Frame { origin, u, v: cross(n, u), n })
    }

    /// (along u, along v, along n).
    pub fn local(&self, p: V3) -> V3 {
        let d = sub(p, self.origin);
        [dot(d, self.u), dot(d, self.v), dot(d, self.n)]
    }

    pub fn local_dir(&self, d: V3) -> V3 {
        [dot(d, self.u), dot(d, self.v), dot(d, self.n)]
    }

    pub fn world(&self, l: V3) -> V3 {
        add(self.origin, self.dir(l))
    }

    pub fn dir(&self, l: V3) -> V3 {
        add(add(scale(self.u, l[0]), scale(self.v, l[1])), scale(self.n, l[2]))
    }
}

/// Where a vertex's parts are among its floats, for the walls put into an opening.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Layout {
    pub normal: Option<usize>,
    pub uv: Option<usize>,
    /// Four floats: the direction and the handedness.
    pub tangent: Option<usize>,
}

/// Triangles over vertices of `stride` floats, the first three the position; `tags` holds a
/// number per triangle (a collision material).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Soup {
    pub stride: usize,
    pub layout: Layout,
    pub verts: Vec<f32>,
    pub tris: Vec<[u32; 3]>,
    pub tags: Vec<u32>,
}

impl Soup {
    /// A mesh of positions alone, each triangle with its tag.
    pub fn positions(verts: &[V3], tris: &[[u32; 3]], tags: Vec<u32>) -> Soup {
        let mut tags = tags;
        tags.resize(tris.len(), 0);
        Soup { stride: 3, layout: Layout::default(), verts: verts.concat(), tris: tris.to_vec(), tags }
    }

    /// A mesh of the same kind with nothing in it.
    pub fn none_of(&self) -> Soup {
        Soup { stride: self.stride, layout: self.layout, ..Soup::default() }
    }

    /// Its triangles by the ones they hang together with, by the places of their corners.
    pub fn connected(&self) -> Vec<Vec<u32>> {
        let mut by: std::collections::HashMap<[i32; 3], u32> = std::collections::HashMap::new();
        let mut up: Vec<u32> = Vec::new();
        fn root(up: &mut [u32], mut i: u32) -> u32 {
            while up[i as usize] != i {
                up[i as usize] = up[up[i as usize] as usize];
                i = up[i as usize];
            }
            i
        }
        let mut of = Vec::with_capacity(self.tris.len());
        for t in &self.tris {
            let ids = t.map(|i| {
                let k = self.pos(i).map(|v| (v * 20.0).round() as i32);
                *by.entry(k).or_insert_with(|| {
                    up.push(up.len() as u32);
                    up.len() as u32 - 1
                })
            });
            let a = root(&mut up, ids[0]);
            for i in &ids[1..] {
                let b = root(&mut up, *i);
                up[b as usize] = a;
            }
            of.push(ids[0]);
        }
        let mut at: std::collections::HashMap<u32, usize> = std::collections::HashMap::new();
        let mut out: Vec<Vec<u32>> = Vec::new();
        for (t, i) in of.into_iter().enumerate() {
            let r = root(&mut up, i);
            let k = *at.entry(r).or_insert_with(|| {
                out.push(Vec::new());
                out.len() - 1
            });
            out[k].push(t as u32);
        }
        out
    }

    /// Only these of its triangles, over the same vertices.
    pub fn only(&self, tris: &[u32]) -> Soup {
        let mut s = Soup { tris: tris.iter().map(|&t| self.tris[t as usize]).collect(), tags: tris.iter().map(|&t| self.tags[t as usize]).collect(), stride: self.stride, layout: self.layout, verts: self.verts.clone() };
        s.compact();
        s
    }

    pub fn vertex_count(&self) -> usize {
        self.verts.len().checked_div(self.stride).unwrap_or(0)
    }

    pub fn pos(&self, i: u32) -> V3 {
        let o = i as usize * self.stride;
        [self.verts[o], self.verts[o + 1], self.verts[o + 2]]
    }

    fn vertex(&self, i: u32) -> &[f32] {
        let o = i as usize * self.stride;
        &self.verts[o..o + self.stride]
    }

    fn push(&mut self, v: &[f32]) -> u32 {
        let i = self.vertex_count() as u32;
        self.verts.extend_from_slice(v);
        i
    }

    pub fn bounds(&self) -> Option<(V3, V3)> {
        let mut out: Option<(V3, V3)> = None;
        for t in &self.tris {
            for &i in t {
                let p = self.pos(i);
                let (lo, hi) = out.get_or_insert((p, p));
                for k in 0..3 {
                    lo[k] = lo[k].min(p[k]);
                    hi[k] = hi[k].max(p[k]);
                }
            }
        }
        out
    }

    /// The enclosed volume of a closed mesh (signed by its winding).
    pub fn volume(&self) -> f32 {
        self.tris.iter().map(|t| dot(self.pos(t[0]), cross(self.pos(t[1]), self.pos(t[2]))) as f64 / 6.0).sum::<f64>() as f32
    }

    /// The sum of the triangles' areas as vectors: nothing for a closed mesh.
    pub fn open_area(&self) -> V3 {
        let mut s = [0.0; 3];
        for t in &self.tris {
            let a = self.pos(t[0]);
            s = add(s, scale(cross(sub(self.pos(t[1]), a), sub(self.pos(t[2]), a)), 0.5));
        }
        s
    }

    /// Drop the vertices no triangle uses.
    pub fn compact(&mut self) {
        let mut to = vec![u32::MAX; self.vertex_count()];
        let mut verts = Vec::with_capacity(self.verts.len());
        let mut n = 0;
        for t in &mut self.tris {
            for i in t {
                let k = *i as usize;
                if to[k] == u32::MAX {
                    to[k] = n;
                    n += 1;
                    verts.extend_from_slice(&self.verts[k * self.stride..(k + 1) * self.stride]);
                }
                *i = to[k];
            }
        }
        self.verts = verts;
    }

    /// Whether the winding is the other way round than the stored normals: the walls put
    /// in are then wound so too. `false` without normals.
    pub fn wound_back(&self) -> bool {
        let Some(n) = self.layout.normal else { return false };
        let mut s = 0.0f64;
        for t in self.tris.iter().take(400) {
            let a = self.pos(t[0]);
            let g = cross(sub(self.pos(t[1]), a), sub(self.pos(t[2]), a));
            let v = self.vertex(t[0]);
            s += dot(g, [v[n], v[n + 1], v[n + 2]]) as f64;
        }
        s < 0.0
    }
}

/// A corner of a clipped triangle: its place in the frame and its shares of the
/// triangle's three corners.
#[derive(Debug, Clone, Copy)]
struct Corner {
    l: V3,
    w: V3,
}

type Poly = Vec<Corner>;

fn between(a: &Corner, b: &Corner, t: f32) -> Corner {
    let m = |x: V3, y: V3| [x[0] + (y[0] - x[0]) * t, x[1] + (y[1] - x[1]) * t, x[2] + (y[2] - x[2]) * t];
    Corner { l: m(a.l, b.l), w: m(a.w, b.w) }
}

/// Split a convex polygon by a signed distance: (the part at or over 0, the part under).
fn split(p: &Poly, d: impl Fn(&Corner) -> f32) -> (Option<Poly>, Option<Poly>) {
    const EPS: f32 = 1e-4;
    let ds: Vec<f32> = p.iter().map(d).collect();
    if ds.iter().all(|&x| x >= -EPS) {
        return (Some(p.clone()), None);
    }
    if ds.iter().all(|&x| x <= EPS) {
        return (None, Some(p.clone()));
    }
    let (mut over, mut under) = (Vec::with_capacity(p.len() + 1), Vec::with_capacity(p.len() + 1));
    for i in 0..p.len() {
        let j = (i + 1) % p.len();
        let (a, b) = (ds[i], ds[j]);
        if a >= -EPS {
            over.push(p[i]);
        }
        if a <= EPS {
            under.push(p[i]);
        }
        if (a > EPS && b < -EPS) || (a < -EPS && b > EPS) {
            let c = between(&p[i], &p[j], a / (a - b));
            over.push(c);
            under.push(c);
        }
    }
    let keep = |q: Poly| (q.len() >= 3).then_some(q);
    (keep(over), keep(under))
}

/// A convex outline in a frame's (u, v), counter-clockwise, reaching from `lo` to `hi`
/// along n.
#[derive(Debug, Clone, PartialEq)]
pub struct Prism {
    pub poly: Vec<V2>,
    pub lo: f32,
    pub hi: f32,
}

fn poly_bounds(p: impl Iterator<Item = V2>) -> (V2, V2) {
    let (mut lo, mut hi) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
    for q in p {
        for k in 0..2 {
            lo[k] = lo[k].min(q[k]);
            hi[k] = hi[k].max(q[k]);
        }
    }
    (lo, hi)
}

/// `p` less the prism: the parts outside go to `out`, the part inside is returned.
fn subtract(p: &Poly, prism: &Prism, out: &mut Vec<Poly>) -> Option<Poly> {
    let mut rest = p.clone();
    let n = prism.poly.len();
    for i in 0..n {
        let (a, b) = (prism.poly[i], prism.poly[(i + 1) % n]);
        let e = [b[0] - a[0], b[1] - a[1]];
        let l = (e[0] * e[0] + e[1] * e[1]).sqrt();
        if l < 1e-6 {
            continue;
        }
        let e = [e[0] / l, e[1] / l];
        let (inside, outside) = split(&rest, |c| e[0] * (c.l[1] - a[1]) - e[1] * (c.l[0] - a[0]));
        out.extend(outside);
        rest = inside?;
    }
    for (sign, at) in [(1.0, prism.lo), (-1.0, prism.hi)] {
        if at.is_finite() {
            let (inside, outside) = split(&rest, |c| sign * (c.l[2] - at));
            out.extend(outside);
            rest = inside?;
        }
    }
    Some(rest)
}

/// Where a line along the frame's n meets the mesh: how far along n, whether the surface
/// there faces +n, and which triangle, at which shares of its corners.
#[derive(Debug, Clone, Copy)]
struct Meet {
    w: f32,
    front: bool,
    tri: u32,
    share: V3,
}

/// A stretch of a line inside the mesh, from `top` down to `bottom` along n.
#[derive(Debug, Clone, Copy)]
struct Stretch {
    top: f32,
    bottom: f32,
    tri: u32,
    share: V3,
}

/// The triangles of a mesh in a frame, sorted into squares of (u, v) so that a line along
/// n asks few of them.
struct Lines<'a> {
    soup: &'a Soup,
    local: Vec<V3>,
    lo: V2,
    step: f32,
    size: [usize; 2],
    bins: Vec<Vec<u32>>,
}

impl<'a> Lines<'a> {
    /// `within`: only the triangles reaching into this rectangle.
    fn new(soup: &'a Soup, frame: &Frame, within: (V2, V2)) -> Lines<'a> {
        let local: Vec<V3> = (0..soup.vertex_count() as u32).map(|i| frame.local(soup.pos(i))).collect();
        let (lo, hi) = within;
        let span = (hi[0] - lo[0]).max(hi[1] - lo[1]).max(1e-3);
        let step = span / 24.0;
        let size = [((hi[0] - lo[0]) / step) as usize + 1, ((hi[1] - lo[1]) / step) as usize + 1];
        let mut bins = vec![Vec::new(); size[0] * size[1]];
        for (i, t) in soup.tris.iter().enumerate() {
            let (a, b) = poly_bounds(t.iter().map(|&k| [local[k as usize][0], local[k as usize][1]]));
            if a[0] > hi[0] || a[1] > hi[1] || b[0] < lo[0] || b[1] < lo[1] {
                continue;
            }
            let at = |v: f32, k: usize| (((v - lo[k]) / step).max(0.0) as usize).min(size[k] - 1);
            for y in at(a[1] - 1e-3, 1)..=at(b[1] + 1e-3, 1) {
                for x in at(a[0] - 1e-3, 0)..=at(b[0] + 1e-3, 0) {
                    bins[y * size[0] + x].push(i as u32);
                }
            }
        }
        Lines { soup, local, lo, step, size, bins }
    }

    /// Every surface the line at `p` meets between `lo` and `hi`, from +n downwards.
    fn meets(&self, p: V2, lo: f32, hi: f32) -> Vec<Meet> {
        let at = |k: usize| (((p[k] - self.lo[k]) / self.step).max(0.0) as usize).min(self.size[k] - 1);
        let mut out: Vec<Meet> = Vec::new();
        for &i in &self.bins[at(1) * self.size[0] + at(0)] {
            let t = self.soup.tris[i as usize];
            let [a, b, c] = t.map(|k| self.local[k as usize]);
            let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
            // Edge on: a wall along n, met by no line.
            let long = [sub(b, a), sub(c, b), sub(a, c)].into_iter().map(|e| dot(e, e)).fold(0.0, f32::max);
            if area.abs() <= 1e-5 * long.max(1e-6) {
                continue;
            }
            let wb = ((p[0] - a[0]) * (c[1] - a[1]) - (p[1] - a[1]) * (c[0] - a[0])) / area;
            let wc = ((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])) / area;
            let wa = 1.0 - wb - wc;
            const IN: f32 = -1e-4;
            if wa < IN || wb < IN || wc < IN {
                continue;
            }
            let w = a[2] * wa + b[2] * wb + c[2] * wc;
            if w < lo || w > hi {
                continue;
            }
            let share = [wa, wb, wc];
            out.push(Meet { w, front: self.faces(t, share, area > 0.0), tri: i, share });
        }
        out.sort_by(|a, b| b.w.total_cmp(&a.w));
        // One surface met on the edge of two of its triangles is met once.
        out.dedup_by(|b, a| (a.w - b.w).abs() < 2e-3 && a.front == b.front);
        out
    }

    /// Whether a triangle faces +n: by its stored normals, else by its winding.
    fn faces(&self, t: [u32; 3], share: V3, wound: bool) -> bool {
        let Some(k) = self.soup.layout.normal else { return wound };
        let mut n = [0.0; 3];
        for (i, s) in t.iter().zip(share) {
            let v = self.soup.vertex(*i);
            n = add(n, scale([v[k], v[k + 1], v[k + 2]], s));
        }
        let [a, b, c] = t.map(|i| self.soup.pos(i));
        let g = cross(sub(b, a), sub(c, a));
        let same = dot(g, n);
        if same.abs() < 1e-9 {
            return wound;
        }
        // The winding seen along n, turned round when the stored normal says so.
        if same > 0.0 {
            wound
        } else {
            !wound
        }
    }

    /// The stretches of the line at `p` inside the mesh. Without normals (collision) the
    /// surfaces are paired in order; with them, one facing +n opens a stretch and one
    /// facing away closes it. A sheet with no back gets one of `sheet` deep (0: none).
    fn stretches(&self, p: V2, lo: f32, hi: f32, sheet: f32) -> Vec<Stretch> {
        let m = self.meets(p, lo, hi);
        let mut out = Vec::new();
        if self.soup.layout.normal.is_none() {
            for pair in m.chunks(2) {
                if let [a, b] = pair {
                    if a.w - b.w > 1e-3 {
                        out.push(Stretch { top: a.w, bottom: b.w, tri: a.tri, share: a.share });
                    }
                }
            }
            return out;
        }
        let mut open: Option<(Meet, u32)> = None;
        let lone = |a: Meet, out: &mut Vec<Stretch>| {
            if sheet > 0.0 {
                out.push(Stretch { top: a.w, bottom: a.w - sheet, tri: a.tri, share: a.share });
            }
        };
        for a in m {
            open = match (open, a.front) {
                (None, true) => Some((a, 1)),
                (None, false) => {
                    lone(a, &mut out);
                    None
                }
                (Some((o, n)), true) => Some((o, n + 1)),
                (Some((o, 1)), false) => {
                    if o.w - a.w > 1e-3 {
                        out.push(Stretch { top: o.w, bottom: a.w, tri: o.tri, share: o.share });
                    }
                    None
                }
                (Some((o, n)), false) => Some((o, n - 1)),
            };
        }
        if let Some((o, _)) = open {
            lone(o, &mut out);
        }
        out
    }

    /// The first surface facing +n that the line at `p` meets, from `hi` down.
    fn front(&self, p: V2, lo: f32, hi: f32) -> Option<Meet> {
        self.meets(p, lo, hi).into_iter().find(|m| m.front || self.soup.layout.normal.is_none())
    }
}

/// The nearest and farthest surface a mesh has under each of many points of a frame.
pub struct Probe<'a>(Lines<'a>);

impl<'a> Probe<'a> {
    pub fn new(soup: &'a Soup, frame: &Frame, lo: V2, hi: V2) -> Probe<'a> {
        Probe(Lines::new(soup, frame, (lo, hi)))
    }

    /// (highest along n, lowest along n) at `p`; `None` where there is nothing.
    pub fn span(&self, p: V2) -> Option<(f32, f32)> {
        let m = self.0.meets(p, f32::NEG_INFINITY, f32::INFINITY);
        Some((m.first()?.w, m.last()?.w))
    }
}

/// The point of a mesh nearest to `p`, with its triangle's normal turned towards `p`.
pub fn nearest(soup: &Soup, p: V3) -> Option<(V3, V3)> {
    let mut best: Option<(f32, V3, V3)> = None;
    for t in &soup.tris {
        let [a, b, c] = t.map(|i| soup.pos(i));
        let q = nearest_on(p, a, b, c);
        let d = sub(p, q);
        let dd = dot(d, d);
        if best.as_ref().is_none_or(|b| dd < b.0) {
            let Some(n) = unit(cross(sub(b, a), sub(c, a))) else { continue };
            best = Some((dd, q, if dot(n, d) < 0.0 { scale(n, -1.0) } else { n }));
        }
    }
    best.map(|(_, q, n)| (q, n))
}

/// The point of a triangle nearest to `p`: in it, or on the nearest of its sides.
fn nearest_on(p: V3, a: V3, b: V3, c: V3) -> V3 {
    let n = cross(sub(b, a), sub(c, a));
    let nn = dot(n, n);
    if nn > 1e-12 {
        let q = sub(p, scale(n, dot(sub(p, a), n) / nn));
        let inside = |x: V3, y: V3| dot(cross(sub(y, x), sub(q, x)), n) >= 0.0;
        if inside(a, b) && inside(b, c) && inside(c, a) {
            return q;
        }
    }
    let side = |x: V3, y: V3| {
        let e = sub(y, x);
        let t = (dot(sub(p, x), e) / dot(e, e).max(1e-12)).clamp(0.0, 1.0);
        add(x, scale(e, t))
    };
    let far = |q: V3| dot(sub(p, q), sub(p, q));
    [side(a, b), side(b, c), side(c, a)].into_iter().min_by(|x, y| far(*x).total_cmp(&far(*y))).unwrap_or(a)
}

fn blend(soup: &Soup, t: [u32; 3], w: V3, out: &mut Vec<f32>) {
    let (a, b, c) = (soup.vertex(t[0]), soup.vertex(t[1]), soup.vertex(t[2]));
    out.extend((0..soup.stride).map(|k| a[k] * w[0] + b[k] * w[1] + c[k] * w[2]));
}

/// A vertex of an inside wall: the surface's own at `meet`, put at `place`, its texture
/// carried on by `along` (in the frame's u and v) as if the surface were folded in.
fn wall_vertex(lines: &Lines, frame: &Frame, tri: u32, share: V3, place: V3, normal: V3, along: V2) -> Vec<f32> {
    let soup = lines.soup;
    let t = soup.tris[tri as usize];
    let mut v = Vec::with_capacity(soup.stride);
    blend(soup, t, share, &mut v);
    let p = frame.world(place);
    v[..3].copy_from_slice(&p);
    if let Some(k) = soup.layout.normal {
        v[k..k + 3].copy_from_slice(&frame.dir(normal));
    }
    if let Some(k) = soup.layout.uv {
        let [a, b, c] = t.map(|i| lines.local[i as usize]);
        let [ta, tb, tc] = t.map(|i| {
            let x = soup.vertex(i);
            [x[k], x[k + 1]]
        });
        let (e1, e2) = ([b[0] - a[0], b[1] - a[1]], [c[0] - a[0], c[1] - a[1]]);
        let det = e1[0] * e2[1] - e1[1] * e2[0];
        if det.abs() > 1e-6 {
            // How far along the triangle's edges `along` goes.
            let s = (along[0] * e2[1] - along[1] * e2[0]) / det;
            let r = (e1[0] * along[1] - e1[1] * along[0]) / det;
            for j in 0..2 {
                v[k + j] += s * (tb[j] - ta[j]) + r * (tc[j] - ta[j]);
            }
        }
    }
    v
}

/// How the walls of an opening are put in.
struct Walls<'a, 'b> {
    lines: &'a Lines<'b>,
    frame: &'a Frame,
    lo: f32,
    hi: f32,
    /// The edge shown by a sheet with no back.
    sheet: f32,
    /// They are a piece's own outside, seen from the other side.
    outward: bool,
    /// The mesh is wound the other way round than its normals.
    back: bool,
}

impl Walls<'_, '_> {
    fn stretches(&self, p: V2) -> Vec<Stretch> {
        self.lines.stretches(p, self.lo, self.hi, self.sheet)
    }

    /// The walls between corners `a` and `b`, counter-clockwise round the opening. Where
    /// the mesh ends on the way (an earlier hole, its own edge), the wall ends there.
    fn put(&self, a: V2, b: V2, sa: &[Stretch], sb: &[Stretch], out: &mut Soup) {
        let e = [b[0] - a[0], b[1] - a[1]];
        let l = (e[0] * e[0] + e[1] * e[1]).sqrt();
        if l < 1e-4 {
            return;
        }
        let over = |s: &Stretch, o: &Stretch| s.top.min(o.top) - s.bottom.max(o.bottom);
        let partner = |s: &Stretch, of: &[Stretch]| of.iter().filter(|o| over(s, o) > -2.0).max_by(|x, y| over(s, x).total_cmp(&over(s, y))).copied();
        let at = |t: f32| [a[0] + e[0] * t, a[1] + e[1] * t];
        // As far as the stretch goes on from one corner towards the other.
        let end = |s: &Stretch, from: f32, to: f32| {
            let (mut good, mut bad, mut last) = (from, to, *s);
            for _ in 0..14 {
                let mid = (good + bad) / 2.0;
                match partner(s, &self.stretches(at(mid))) {
                    Some(o) => (good, last) = (mid, o),
                    None => bad = mid,
                }
            }
            (at(good), last)
        };
        for s in sa {
            match partner(s, sb) {
                Some(o) => self.quad(a, b, s, &o, out),
                None => {
                    let (q, o) = end(s, 0.0, 1.0);
                    self.quad(a, q, s, &o, out);
                }
            }
        }
        for s in sb.iter().filter(|s| partner(s, sa).is_none()) {
            let (q, o) = end(s, 1.0, 0.0);
            self.quad(q, b, &o, s, out);
        }
    }

    fn quad(&self, a: V2, b: V2, sa: &Stretch, sb: &Stretch, out: &mut Soup) {
        let e = [b[0] - a[0], b[1] - a[1]];
        let l = (e[0] * e[0] + e[1] * e[1]).sqrt();
        if l < 1e-4 {
            return;
        }
        let (ex, ey) = (e[0] / l, e[1] / l);
        // Into the opening: to the left of the side.
        let into = if self.outward { [ey, -ex, 0.0] } else { [-ey, ex, 0.0] };
        let at = |st: &Stretch, p: V2, w: f32| {
            let d = st.top - w;
            wall_vertex(self.lines, self.frame, st.tri, st.share, [p[0], p[1], w], into, [-into[0] * d, -into[1] * d])
        };
        let i = [at(sa, a, sa.top), at(sb, b, sb.top), at(sb, b, sb.bottom), at(sa, a, sa.bottom)].map(|v| out.push(&v));
        let tag = self.lines.soup.tags[sa.tri as usize];
        for t in [[i[0], i[1], i[2]], [i[0], i[2], i[3]]] {
            out.tris.push(if self.outward != self.back { [t[0], t[2], t[1]] } else { t });
            out.tags.push(tag);
        }
    }
}

/// Emit clipped polygons of triangle `t` as triangles.
fn emit(from: &Soup, t: [u32; 3], tag: u32, polys: &[Poly], out: &mut Soup, buf: &mut Vec<f32>) {
    for p in polys {
        let ids: Vec<u32> = p
            .iter()
            .map(|c| {
                buf.clear();
                blend(from, t, c.w, buf);
                out.push(buf)
            })
            .collect();
        for k in 1..ids.len() - 1 {
            // A sliver of no area is left out.
            let [a, b, c] = [p[0].l, p[k].l, p[k + 1].l];
            let g = cross(sub(b, a), sub(c, a));
            if dot(g, g) > 1e-10 {
                out.tris.push([ids[0], ids[k], ids[k + 1]]);
                out.tags.push(tag);
            }
        }
    }
}

fn whole(local: &[V3], t: [u32; 3]) -> Poly {
    let one = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    t.iter().zip(one).map(|(&i, w)| Corner { l: local[i as usize], w }).collect()
}

/// A round opening: its middle on the surface, in a frame whose n is the surface's normal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hole {
    pub frame: Frame,
    pub radius: f32,
    /// How ragged its edge is: the share of the radius a corner may lie further in.
    pub ragged: f32,
    pub seed: u32,
    /// It goes this far in from the surface; `None`: right through.
    pub deep: Option<f32>,
    /// A sheet with no back shows an edge this deep.
    pub sheet: f32,
    /// How far along n from its middle the surface may lie.
    pub reach: f32,
    /// No hole: the metal is pushed in there, `deep` at its middle.
    pub dent: bool,
}

/// A number in 0..1 out of whole numbers, always the same one.
pub fn hash(a: u32, b: u32, c: u32) -> f32 {
    let mut h = a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA77) ^ c.wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h >> 8) as f32 / (1 << 24) as f32
}

/// The outline of a hole: convex, counter-clockwise, ragged by its seed.
fn outline(h: &Hole) -> Vec<V2> {
    let n = if h.radius < 1.5 { 6 } else if h.radius < 6.0 { 8 } else { 11 };
    let turn = hash(h.seed, 1, 0) * std::f32::consts::TAU;
    let pts: Vec<V2> = (0..n)
        .map(|k| {
            let a = turn + (k as f32 + (hash(h.seed, 2, k) - 0.5) * 0.6 * h.ragged.min(1.0)) / n as f32 * std::f32::consts::TAU;
            let r = h.radius * (1.0 - h.ragged * 0.35 * hash(h.seed, 3, k));
            [a.cos() * r, a.sin() * r]
        })
        .collect();
    hull(pts)
}

/// The convex hull of points, counter-clockwise.
pub(crate) fn hull(mut p: Vec<V2>) -> Vec<V2> {
    p.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    let turn = |o: V2, a: V2, b: V2| (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
    let half = |pts: &mut dyn Iterator<Item = V2>| {
        let mut h: Vec<V2> = Vec::new();
        for q in pts {
            while h.len() >= 2 && turn(h[h.len() - 2], h[h.len() - 1], q) <= 1e-6 {
                h.pop();
            }
            h.push(q);
        }
        h.pop();
        h
    };
    let mut lower = half(&mut p.iter().copied());
    lower.extend(half(&mut p.iter().rev().copied()));
    lower
}

/// Cut a round hole or a crater into the meshes of one object (all in the same space).
/// `false`: nothing of them lies there, and nothing was changed.
pub fn cut_hole(parts: &mut [Soup], h: &Hole) -> bool {
    let mut changed = false;
    for soup in parts.iter_mut() {
        if let Some(s) = if h.dent { dented(soup, h) } else { cut_one(soup, h) } {
            *soup = s;
            changed = true;
        }
    }
    changed
}

fn cut_one(soup: &Soup, h: &Hole) -> Option<Soup> {
    let f = &h.frame;
    // Off at once when no corner is near: the usual case for an object of many shapes.
    let poly = outline(h);
    let (plo, phi) = poly_bounds(poly.iter().copied());
    let near = |t: &[u32; 3]| {
        let l = t.map(|i| f.local(soup.pos(i)));
        (0..2).all(|k| l.iter().any(|c| c[k] >= plo[k]) && l.iter().any(|c| c[k] <= phi[k])) && l.iter().any(|c| c[2] >= -h.reach) && l.iter().any(|c| c[2] <= h.reach)
    };
    if !soup.tris.iter().any(near) {
        return None;
    }
    let margin = 0.5;
    let lines = Lines::new(soup, f, ([plo[0] - margin, plo[1] - margin], [phi[0] + margin, phi[1] + margin]));
    let back = soup.wound_back();
    match h.deep {
        None => {
            let walls = Walls { lines: &lines, frame: f, lo: -h.reach, hi: h.reach, sheet: h.sheet, outward: false, back };
            let st: Vec<Vec<Stretch>> = poly.iter().map(|&p| walls.stretches(p)).collect();
            let prism = Prism { poly: poly.clone(), lo: -h.reach, hi: h.reach };
            let mut out = take_out(soup, &lines.local, &prism)?;
            let n = poly.len();
            for i in 0..n {
                let j = (i + 1) % n;
                walls.put(poly[i], poly[j], &st[i], &st[j], &mut out);
            }
            Some(out)
        }
        Some(deep) => crater(soup, &lines, h, poly, deep, back),
    }
}

/// The mesh with its surface pushed in about the middle of `h`: its triangles there are made
/// small enough to bend first. An edge is halved by its own two ends alone, so the faces on
/// both its sides halve it alike and no crack opens.
fn dented(soup: &Soup, h: &Hole) -> Option<Soup> {
    let (f, r, deep) = (&h.frame, h.radius, h.deep?);
    let within = |l: V3| l[2].abs() <= h.reach;
    // An edge is halved while it is long for how far off the middle it is: finer and finer
    // towards the dent, also in the middle of a big triangle no edge of which comes near.
    let halved = |a: V3, b: V3| {
        // The nearest the edge comes to the middle, seen along n.
        let (a, b) = if a < b { (a, b) } else { (b, a) };
        let e = [b[0] - a[0], b[1] - a[1]];
        let t = (-(a[0] * e[0] + a[1] * e[1]) / (e[0] * e[0] + e[1] * e[1]).max(1e-9)).clamp(0.0, 1.0);
        let w = a[2] + (b[2] - a[2]) * t;
        let (off, long) = ((a[0] + e[0] * t).hypot(a[1] + e[1] * t), len(sub(a, b)));
        long > r * 0.42 && off < r + long * 0.9 && w.abs() <= h.reach + long * 0.9
    };
    // Only where the surface lies in the dent's reach: not the thing's far side.
    let faces = |l: [V3; 3]| {
        let g = cross(sub(l[1], l[0]), sub(l[2], l[0]));
        let at = if g[2].abs() > 1e-6 { l[0][2] + (g[0] * l[0][0] + g[1] * l[0][1]) / g[2] } else { f32::INFINITY };
        at.abs() <= h.reach || l.iter().any(|c| within(*c) && c[0].hypot(c[1]) <= r)
    };
    let mut local: Vec<V3> = (0..soup.vertex_count() as u32).map(|i| f.local(soup.pos(i))).collect();
    // Nothing of it under the dent: left as it is.
    let under = |l: [V3; 3]| {
        let edge = |a: V3, b: V3| {
            let e = [b[0] - a[0], b[1] - a[1]];
            let t = (-(a[0] * e[0] + a[1] * e[1]) / (e[0] * e[0] + e[1] * e[1]).max(1e-9)).clamp(0.0, 1.0);
            (a[0] + e[0] * t).hypot(a[1] + e[1] * t) < r
        };
        let side = |a: V3, b: V3| a[0] * b[1] - a[1] * b[0];
        let s = [side(l[0], l[1]), side(l[1], l[2]), side(l[2], l[0])];
        faces(l) && (edge(l[0], l[1]) || edge(l[1], l[2]) || edge(l[2], l[0]) || s.iter().all(|v| *v >= 0.0) || s.iter().all(|v| *v <= 0.0))
    };
    if !soup.tris.iter().any(|t| under(t.map(|i| local[i as usize]))) {
        return None;
    }
    let hit = |l: [V3; 3]| under(l) || halved(l[0], l[1]) || halved(l[1], l[2]) || halved(l[2], l[0]);
    let mut out = Soup { stride: soup.stride, layout: soup.layout, verts: soup.verts.clone(), tris: Vec::with_capacity(soup.tris.len()), tags: Vec::with_capacity(soup.tris.len()) };
    let mut work: Vec<([u32; 3], u32)> = Vec::new();
    for (t, &tag) in soup.tris.iter().zip(&soup.tags) {
        if hit(t.map(|i| local[i as usize])) {
            work.push((*t, tag));
        } else {
            out.tris.push(*t);
            out.tags.push(tag);
        }
    }
    const MOST: usize = 6000;
    for _ in 0..12 {
        let mut mids: std::collections::HashMap<(u32, u32), Option<u32>> = std::collections::HashMap::new();
        let mut next = Vec::with_capacity(work.len() * 2);
        let mut split_any = false;
        for (t, tag) in &work {
            let m: [Option<u32>; 3] = std::array::from_fn(|k| {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                *mids.entry((a.min(b), a.max(b))).or_insert_with(|| {
                    let (la, lb) = (local[a as usize], local[b as usize]);
                    if !halved(la, lb) {
                        return None;
                    }
                    let v: Vec<f32> = out.vertex(a).iter().zip(out.vertex(b)).map(|(x, y)| (x + y) * 0.5).collect();
                    local.push(scale(add(la, lb), 0.5));
                    Some(out.push(&v))
                })
            });
            split_any |= m.iter().any(Option::is_some);
            let mut put = |a: u32, b: u32, c: u32| next.push(([a, b, c], *tag));
            match m {
                [None, None, None] => put(t[0], t[1], t[2]),
                [Some(x), Some(y), Some(z)] => {
                    put(t[0], x, z);
                    put(x, t[1], y);
                    put(z, y, t[2]);
                    put(x, y, z);
                }
                _ => {
                    // Turned so that the first side is halved and the last is not.
                    let k = (0..3).find(|&k| m[k].is_some() && m[(k + 2) % 3].is_none()).unwrap_or(0);
                    let (a, b, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
                    let x = m[k].unwrap_or(a);
                    match m[(k + 1) % 3] {
                        Some(y) => {
                            put(x, b, y);
                            put(a, x, y);
                            put(a, y, c);
                        }
                        None => {
                            put(a, x, c);
                            put(x, b, c);
                        }
                    }
                }
            }
        }
        work = next;
        if !split_any || work.len() > MOST {
            break;
        }
    }
    for (t, tag) in work {
        out.tris.push(t);
        out.tags.push(tag);
    }
    let mut moved = false;
    for (i, l) in local.iter().enumerate() {
        let d = l[0].hypot(l[1]) / r;
        if d >= 1.0 || !within(*l) {
            continue;
        }
        moved = true;
        let k = 1.0 - d * d;
        // Not a clean bowl: struck metal buckles.
        let rough = 0.8 + 0.2 * (l[1].atan2(l[0]) * 3.0 + h.seed as f32).sin() * d;
        let (at, v) = (i * out.stride, scale(f.n, -deep * k * k * rough));
        for a in 0..3 {
            out.verts[at + a] += v[a];
        }
        let slope = 4.0 * deep * d * k / r;
        let way = if d > 1e-4 { [l[0] / (d * r), l[1] / (d * r)] } else { [0.0; 2] };
        let grad = f.dir([way[0] * slope, way[1] * slope, 0.0]);
        for a in [out.layout.normal, out.layout.tangent].into_iter().flatten() {
            let o = at + a;
            let was = [out.verts[o], out.verts[o + 1], out.verts[o + 2]];
            let turned = if Some(a) == out.layout.normal { sub(was, scale(grad, dot(f.n, was))) } else { sub(was, scale(f.n, dot(grad, was))) };
            if let Some(u) = unit(turned) {
                out.verts[o..o + 3].copy_from_slice(&u);
            }
        }
    }
    moved.then_some(out)
}

/// A box in a frame: its lowest and highest corner there.
pub type Boxed = (Frame, V3, V3);

/// Take what hangs together and lies wholly in one of the boxes out of an object's meshes,
/// or (`keep`) return it alone: a sheet with its battens and its rivets, a board with its
/// nails. With, by box, whether that was all of the part: most of its breadth is covered by
/// what was taken, so nothing has to be cut out for it.
pub fn take_boxed(parts: &[Soup], boxes: &[Boxed], keep: bool) -> (Vec<Soup>, Vec<bool>) {
    let mut cover = vec![0.0f32; boxes.len()];
    let out = parts
        .iter()
        .map(|s| {
            if boxes.is_empty() || s.tris.is_empty() {
                return if keep { s.none_of() } else { s.clone() };
            }
            let inside = |p: V3, b: &Boxed| {
                let l = b.0.local(p);
                (0..3).all(|k| l[k] >= b.1[k] && l[k] <= b.2[k])
            };
            let mut take: Vec<u32> = Vec::new();
            let mut stay: Vec<u32> = Vec::new();
            for c in s.connected() {
                let first = s.pos(s.tris[c[0] as usize][0]);
                let of = (0..boxes.len()).filter(|&k| inside(first, &boxes[k])).find(|&k| c.iter().flat_map(|&t| s.tris[t as usize]).all(|i| inside(s.pos(i), &boxes[k])));
                let Some(k) = of else {
                    stay.extend(c);
                    continue;
                };
                for &t in &c {
                    let [a, b, d] = s.tris[t as usize].map(|i| s.pos(i));
                    cover[k] += dot(cross(sub(b, a), sub(d, a)), boxes[k].0.n).abs() * 0.5;
                }
                take.extend(c);
            }
            match (keep, take.is_empty()) {
                (true, true) => s.none_of(),
                (true, false) => s.only(&take),
                (false, true) => s.clone(),
                (false, false) => s.only(&stay),
            }
        })
        .collect();
    let all = boxes.iter().zip(cover).map(|(b, c)| c >= 0.4 * (b.2[0] - b.1[0]) * (b.2[1] - b.1[1])).collect();
    (out, all)
}

/// [`cut_patches`] of one sheet or board among many, out of meshes at hand: only the
/// triangles about it are touched.
pub fn cut_out(parts: &mut [Soup], frame: &Frame, corners: &[V2], patches: &[Patch], depth: Depth, sheet: f32) {
    let Depth::Slab(lo, hi) = depth else { return };
    let (a, b) = poly_bounds(patches.iter().flat_map(|p| p.corners).map(|c| corners[c as usize]));
    let (a, b) = ([a[0] - 1.0, a[1] - 1.0, lo], [b[0] + 1.0, b[1] + 1.0, hi]);
    // Its box in the object's own directions, for a quick look.
    let far: V3 = std::array::from_fn(|k| frame.u[k].abs() * (b[0] - a[0]) * 0.5 + frame.v[k].abs() * (b[1] - a[1]) * 0.5 + frame.n[k].abs() * (b[2] - a[2]) * 0.5);
    let mid = frame.world(scale(add(a, b), 0.5));
    for s in parts {
        let (mut near, mut rest) = (Vec::new(), Vec::new());
        for (i, t) in s.tris.iter().enumerate() {
            let p = t.map(|i| s.pos(i));
            let by = (0..3).all(|k| p.iter().any(|q| q[k] > mid[k] - far[k]) && p.iter().any(|q| q[k] < mid[k] + far[k]));
            if by { &mut near } else { &mut rest }.push(i as u32);
        }
        if near.is_empty() {
            continue;
        }
        let mut to: std::collections::HashMap<u32, u32> = std::collections::HashMap::new();
        let mut part = s.none_of();
        for &t in &near {
            let ids = s.tris[t as usize].map(|i| *to.entry(i).or_insert_with(|| part.push(s.vertex(i))));
            part.tris.push(ids);
            part.tags.push(s.tags[t as usize]);
        }
        let cut = cut_patches(&[part], frame, corners, patches, depth, sheet, false).pop().unwrap_or_default();
        let from = s.vertex_count() as u32;
        (s.tris, s.tags) = (rest.iter().map(|&t| s.tris[t as usize]).collect(), rest.iter().map(|&t| s.tags[t as usize]).collect());
        s.verts.extend_from_slice(&cut.verts);
        s.tris.extend(cut.tris.iter().map(|t| t.map(|i| i + from)));
        s.tags.extend_from_slice(&cut.tags);
    }
}

/// The mesh less a prism, without walls; `None` when it takes nothing.
fn take_out(soup: &Soup, local: &[V3], prism: &Prism) -> Option<Soup> {
    let (lo, hi) = poly_bounds(prism.poly.iter().copied());
    let mut out = Soup { stride: soup.stride, layout: soup.layout, verts: soup.verts.clone(), tris: Vec::with_capacity(soup.tris.len() + 32), tags: Vec::with_capacity(soup.tris.len() + 32) };
    let (mut parts, mut buf, mut took) = (Vec::new(), Vec::new(), false);
    for (t, &tag) in soup.tris.iter().zip(&soup.tags) {
        let l = t.map(|i| local[i as usize]);
        let off = |k: usize, a: f32, b: f32| l.iter().all(|c| c[k] <= a) || l.iter().all(|c| c[k] >= b);
        if off(0, lo[0], hi[0]) || off(1, lo[1], hi[1]) || off(2, prism.lo, prism.hi) {
            out.tris.push(*t);
            out.tags.push(tag);
            continue;
        }
        parts.clear();
        if subtract(&whole(local, *t), prism, &mut parts).is_some() {
            took = true;
            emit(soup, *t, tag, &parts, &mut out, &mut buf);
        } else {
            out.tris.push(*t);
            out.tags.push(tag);
        }
    }
    took.then_some(out)
}

/// A bowl taken out of a solid's surface. It is never deeper than leaves the solid
/// something behind it.
fn crater(soup: &Soup, lines: &Lines, h: &Hole, mut poly: Vec<V2>, deep: f32, back: bool) -> Option<Soup> {
    let mid = lines.front([0.0, 0.0], -h.reach, h.reach)?;
    // A corner past the solid's edge is drawn in until it is over it.
    let mut rim = Vec::with_capacity(poly.len());
    for p in &mut poly {
        let mut m = None;
        for _ in 0..5 {
            m = lines.front(*p, mid.w - h.radius * 2.0, mid.w + h.radius * 2.0);
            if m.is_some() {
                break;
            }
            *p = [p[0] * 0.7, p[1] * 0.7];
        }
        rim.push(m?);
    }
    if hull(poly.clone()).len() != poly.len() {
        // Drawn in, the outline is no longer convex: a smaller round one inside it.
        let r = poly.iter().map(|p| (p[0] * p[0] + p[1] * p[1]).sqrt()).fold(f32::INFINITY, f32::min);
        if r < 0.3 || r > h.radius * 0.98 {
            return None;
        }
        let less = Hole { radius: r, ragged: 0.0, ..*h };
        return crater(soup, lines, &less, outline(&less), deep * r / h.radius, back);
    }
    // What stands behind the surface limits the depth.
    let behind = |p: V2| lines.stretches(p, -h.reach * 4.0, h.reach, 0.0).first().map(|s| s.top - s.bottom);
    let thick = behind([0.0, 0.0]).into_iter().chain(poly.iter().filter_map(|&p| behind([p[0] * 0.6, p[1] * 0.6]))).fold(f32::INFINITY, f32::min);
    let deep = deep.min(thick * 0.6);
    if deep < 0.15 {
        return None;
    }
    let low = rim.iter().map(|m| m.w).fold(mid.w, f32::min);
    let high = rim.iter().map(|m| m.w).fold(mid.w, f32::max);
    // Only the skin goes: what the bowl takes the place of.
    let prism = Prism { poly: poly.clone(), lo: low - deep * 0.5, hi: high + deep + 0.5 };
    let mut out = take_out(soup, &lines.local, &prism)?;
    let n = poly.len();
    let mean = rim.iter().map(|m| m.w).sum::<f32>() / n as f32;
    let floor = mean.min(mid.w) - deep;
    let inner: Vec<V3> = (0..n)
        .map(|k| {
            let s = 0.52 + 0.16 * hash(h.seed, 4, k as u32);
            let w = rim[k].w + (floor - rim[k].w) * (0.7 + 0.2 * hash(h.seed, 5, k as u32));
            [poly[k][0] * s, poly[k][1] * s, w]
        })
        .collect();
    let outer: Vec<V3> = (0..n).map(|k| [poly[k][0], poly[k][1], rim[k].w]).collect();
    let bottom = [0.0, 0.0, floor];
    let mut face = |tri: [(V3, usize); 3]| {
        let [a, b, c] = tri.map(|t| t.0);
        let Some(g) = unit(cross(sub(b, a), sub(c, a))) else { return };
        let ids = tri.map(|(p, k)| {
            let along = [p[0] - poly[k][0], p[1] - poly[k][1]];
            let v = wall_vertex(lines, &h.frame, rim[k].tri, rim[k].share, p, g, along);
            out.push(&v)
        });
        out.tris.push(if back { [ids[0], ids[2], ids[1]] } else { ids });
        out.tags.push(soup.tags[rim[tri[0].1].tri as usize]);
    };
    for i in 0..n {
        let j = (i + 1) % n;
        face([(outer[i], i), (outer[j], j), (inner[j], j)]);
        face([(outer[i], i), (inner[j], j), (inner[i], i)]);
        face([(inner[i], i), (inner[j], j), (bottom, i)]);
    }
    Some(out)
}

/// One patch of a panel to take out: a convex outline over four shared corners.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Patch {
    /// Its corners, counter-clockwise, as numbers into the corner list.
    pub corners: [u32; 4],
    /// Which of its sides (from corner k to k + 1) stand against what is left: a wall is
    /// put in there.
    pub open: [bool; 4],
}

/// How much of what lies under a patch goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Depth {
    /// Everything along n.
    Through,
    /// The first surface met from +n and this much behind it: the skin of a hollow thing.
    Skin(f32),
    /// What lies between two heights along n: one sheet or board among others.
    Slab(f32, f32),
}

/// Take patches out of an object's meshes, or (`keep`) return what lies under them alone,
/// a piece with its own edges. `sheet`: the edge shown by a sheet with no back.
pub fn cut_patches(parts: &[Soup], frame: &Frame, corners: &[V2], patches: &[Patch], depth: Depth, sheet: f32, keep: bool) -> Vec<Soup> {
    if patches.is_empty() {
        return if keep { parts.iter().map(Soup::none_of).collect() } else { parts.to_vec() };
    }
    let outline = |p: &Patch| p.corners.map(|c| corners[c as usize]);
    let (lo, hi) = poly_bounds(patches.iter().flat_map(outline));
    if let Depth::Slab(a, b) = depth {
        // One of many sheets: most of the object is nowhere near it.
        let near = |s: &Soup| {
            s.tris.iter().any(|t| {
                let l = t.map(|i| frame.local(s.pos(i)));
                let over = |k: usize, a: f32, b: f32| l.iter().any(|c| c[k] > a) && l.iter().any(|c| c[k] < b);
                over(0, lo[0], hi[0]) && over(1, lo[1], hi[1]) && over(2, a, b)
            })
        };
        if !parts.iter().any(near) {
            return if keep { parts.iter().map(Soup::none_of).collect() } else { parts.to_vec() };
        }
    }
    let lines: Vec<Lines> = parts.iter().map(|s| Lines::new(s, frame, ([lo[0] - 1.0, lo[1] - 1.0], [hi[0] + 1.0, hi[1] + 1.0]))).collect();
    // How far each patch reaches along n: for a skin, about the first surface under it.
    let ranges: Vec<Option<(f32, f32)>> = patches
        .iter()
        .map(|p| match depth {
            Depth::Through => Some((f32::NEG_INFINITY, f32::INFINITY)),
            Depth::Slab(a, b) => Some((a, b)),
            Depth::Skin(thick) => {
                let c = outline(p);
                let mid = [c.iter().map(|q| q[0]).sum::<f32>() / 4.0, c.iter().map(|q| q[1]).sum::<f32>() / 4.0];
                let near = c.iter().map(|q| [mid[0] + (q[0] - mid[0]) * 0.96, mid[1] + (q[1] - mid[1]) * 0.96]).chain([mid]);
                let tops: Vec<f32> = near.filter_map(|q| lines.iter().filter_map(|l| l.meets(q, f32::NEG_INFINITY, f32::INFINITY).first().map(|m| m.w)).max_by(f32::total_cmp)).collect();
                let top = tops.iter().copied().max_by(f32::total_cmp)?;
                // A far surface seen past the thing's edge is not its skin.
                let low = tops.iter().copied().filter(|t| top - t < thick * 2.0).min_by(f32::total_cmp)?;
                Some((low - thick, top + 1.0))
            }
        })
        .collect();
    // The patches by squares of the frame, for the triangles to find.
    let step = ((hi[0] - lo[0]).max(hi[1] - lo[1]) / 40.0).max(1.0);
    let size = [((hi[0] - lo[0]) / step) as usize + 1, ((hi[1] - lo[1]) / step) as usize + 1];
    let at = |v: f32, k: usize| (((v - lo[k]) / step).max(0.0) as usize).min(size[k] - 1);
    let mut bins: Vec<Vec<u32>> = vec![Vec::new(); size[0] * size[1]];
    for (i, p) in patches.iter().enumerate() {
        let (a, b) = poly_bounds(outline(p).into_iter());
        for y in at(a[1], 1)..=at(b[1], 1) {
            for x in at(a[0], 0)..=at(b[0], 0) {
                bins[y * size[0] + x].push(i as u32);
            }
        }
    }
    let prisms: Vec<Option<Prism>> = patches.iter().zip(&ranges).map(|(p, r)| r.map(|(lo, hi)| Prism { poly: outline(p).to_vec(), lo, hi })).collect();
    let boxes: Vec<(V2, V2)> = patches.iter().map(|p| poly_bounds(outline(p).into_iter())).collect();
    let mut result = Vec::with_capacity(parts.len());
    for (soup, line) in parts.iter().zip(&lines) {
        let mut out = Soup { stride: soup.stride, layout: soup.layout, verts: if keep { Vec::new() } else { soup.verts.clone() }, tris: Vec::new(), tags: Vec::new() };
        let mut buf = Vec::new();
        let mut asked: Vec<u32> = Vec::new();
        for (t, &tag) in soup.tris.iter().zip(&soup.tags) {
            let l = t.map(|i| line.local[i as usize]);
            let (a, b) = poly_bounds(l.iter().map(|c| [c[0], c[1]]));
            asked.clear();
            if a[0] < hi[0] && a[1] < hi[1] && b[0] > lo[0] && b[1] > lo[1] {
                for y in at(a[1], 1)..=at(b[1], 1) {
                    for x in at(a[0], 0)..=at(b[0], 0) {
                        asked.extend(&bins[y * size[0] + x]);
                    }
                }
                asked.sort_unstable();
                asked.dedup();
            }
            let mut rest = vec![whole(&line.local, *t)];
            let mut taken: Vec<Poly> = Vec::new();
            for &i in &asked {
                let Some(prism) = &prisms[i as usize] else { continue };
                let (pa, pb) = boxes[i as usize];
                let mut next = Vec::with_capacity(rest.len() + 4);
                for p in rest {
                    let (qa, qb) = poly_bounds(p.iter().map(|c| [c.l[0], c.l[1]]));
                    if qa[0] >= pb[0] || qa[1] >= pb[1] || qb[0] <= pa[0] || qb[1] <= pa[1] {
                        next.push(p);
                        continue;
                    }
                    let from = next.len();
                    match subtract(&p, prism, &mut next) {
                        Some(q) => taken.push(q),
                        None => {
                            // Nothing of it goes: it stays in one.
                            next.truncate(from);
                            next.push(p);
                        }
                    }
                }
                rest = next;
            }
            if keep {
                emit(soup, *t, tag, &taken, &mut out, &mut buf);
            } else if taken.is_empty() {
                out.tris.push(*t);
                out.tags.push(tag);
            } else {
                emit(soup, *t, tag, &rest, &mut out, &mut buf);
            }
        }
        let back = soup.wound_back();
        let mut known: std::collections::HashMap<(u32, u32), Vec<Stretch>> = std::collections::HashMap::new();
        for (i, p) in patches.iter().enumerate() {
            let Some((lo, hi)) = ranges[i] else { continue };
            let walls = Walls { lines: line, frame, lo, hi, sheet, outward: keep, back };
            for k in 0..4 {
                if !p.open[k] {
                    continue;
                }
                let (a, b) = (p.corners[k], p.corners[(k + 1) % 4]);
                // Through a wall every patch asks the same of a corner; a skin's reach is
                // its own.
                let key = |c: u32| (c, if matches!(depth, Depth::Skin(_)) { i as u32 } else { 0 });
                for c in [a, b] {
                    known.entry(key(c)).or_insert_with(|| walls.stretches(corners[c as usize]));
                }
                let (sa, sb) = (&known[&key(a)], &known[&key(b)]);
                walls.put(corners[a as usize], corners[b as usize], sa, sb, &mut out);
            }
        }
        result.push(out);
    }
    result
}

/// A box as a closed mesh of outward triangles.
pub fn box_mesh(half: V3) -> (Vec<V3>, Vec<[u32; 3]>) {
    let mut v = Vec::with_capacity(8);
    for i in 0..8u32 {
        let s = |b: u32, h: f32| if i & (1 << b) != 0 { h } else { -h };
        v.push([s(0, half[0]), s(1, half[1]), s(2, half[2])]);
    }
    let q = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    (v, q.iter().flat_map(|f| [[f[0], f[1], f[2]], [f[0], f[2], f[3]]]).collect())
}

/// Where a line meets a mesh: how far along `dir` from `from`, every surface, in order.
pub fn ray_all(soup: &Soup, from: V3, dir: V3, most: f32) -> Vec<f32> {
    let mut out = Vec::new();
    for t in &soup.tris {
        let [a, b, c] = t.map(|i| soup.pos(i));
        let (e1, e2) = (sub(b, a), sub(c, a));
        let p = cross(dir, e2);
        let det = dot(e1, p);
        if det.abs() < 1e-9 {
            continue;
        }
        let s = sub(from, a);
        let u = dot(s, p) / det;
        let q = cross(s, e1);
        let v = dot(dir, q) / det;
        if u < -1e-5 || v < -1e-5 || u + v > 1.0 + 1e-5 {
            continue;
        }
        let d = dot(e2, q) / det;
        if (0.0..=most).contains(&d) {
            out.push(d);
        }
    }
    out.sort_by(f32::total_cmp);
    out.dedup_by(|b, a| (*b - *a).abs() < 1e-3);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) fn wall_soup(half: V3) -> Soup {
        let (v, t) = box_mesh(half);
        // Flat faces with a normal and a texture place per corner: position, normal, uv.
        let mut s = Soup { stride: 8, layout: Layout { normal: Some(3), uv: Some(6), tangent: None }, ..Default::default() };
        for tri in &t {
            let [a, b, c] = tri.map(|i| v[i as usize]);
            let n = unit(cross(sub(b, a), sub(c, a))).unwrap();
            let ids = [a, b, c].map(|p| s.push(&[p[0], p[1], p[2], n[0], n[1], n[2], p[0] / 64.0, p[2] / 64.0]));
            s.tris.push(ids);
            s.tags.push(0);
        }
        s
    }

    fn front(at: V3) -> Frame {
        Frame::facing(at, [0.0, -1.0, 0.0], [0.0, 0.0, 1.0]).unwrap()
    }

    fn area(p: &[V2]) -> f32 {
        (0..p.len()).map(|i| { let (a, b) = (p[i], p[(i + 1) % p.len()]); a[0] * b[1] - a[1] * b[0] }).sum::<f32>() / 2.0
    }

    #[test]
    fn a_box_is_closed_and_wound_outward() {
        let s = wall_soup([10.0, 2.0, 5.0]);
        assert!((s.volume() - 800.0).abs() < 1e-2, "{}", s.volume());
        assert!(len(s.open_area()) < 1e-3);
        assert!(!s.wound_back());
    }

    #[test]
    fn a_hole_through_a_wall_takes_its_own_volume_and_leaves_it_closed() {
        let mut p = [wall_soup([50.0, 3.0, 40.0])];
        let v = p[0].volume();
        let h = Hole { frame: front([4.0, -3.0, 7.0]), radius: 5.0, ragged: 1.0, seed: 9, deep: None, sheet: 0.0, reach: 20.0, dent: false };
        assert!(cut_hole(&mut p, &h));
        let gone = v - p[0].volume();
        let want = area(&outline(&h)) * 6.0;
        assert!(want > 100.0 && (gone - want).abs() < want * 0.01, "{gone} against {want}");
        assert!(len(p[0].open_area()) < 0.05, "{:?}", p[0].open_area());
        // A line through its middle meets nothing; beside it, both faces.
        assert!(ray_all(&p[0], [4.0, -50.0, 7.0], [0.0, 1.0, 0.0], 100.0).is_empty());
        assert_eq!(ray_all(&p[0], [14.0, -50.0, 7.0], [0.0, 1.0, 0.0], 100.0).len(), 2);
    }

    #[test]
    fn the_walls_of_a_hole_face_into_it() {
        let mut p = [wall_soup([50.0, 3.0, 40.0])];
        let before = p[0].tris.len();
        cut_hole(&mut p, &Hole { frame: front([0.0, -3.0, 0.0]), radius: 8.0, ragged: 0.0, seed: 1, deep: None, sheet: 0.0, reach: 20.0, dent: false });
        let s = &p[0];
        assert!(s.tris.len() > before);
        let mut seen = 0;
        for t in &s.tris {
            let m = scale(add(add(s.pos(t[0]), s.pos(t[1])), s.pos(t[2])), 1.0 / 3.0);
            let flat = (m[0] * m[0] + m[2] * m[2]).sqrt();
            let n = s.vertex(t[0]);
            if m[1].abs() < 2.9 && flat < 9.0 {
                seen += 1;
                assert!(n[3] * m[0] + n[5] * m[2] < 0.0, "a wall looks away from the hole");
                let g = cross(sub(s.pos(t[1]), s.pos(t[0])), sub(s.pos(t[2]), s.pos(t[0])));
                assert!(dot(g, [n[3], n[4], n[5]]) > 0.0, "a wall is wound the wrong way");
            }
        }
        assert!(seen >= 12, "{seen}");
    }

    #[test]
    fn two_holes_that_meet_leave_it_closed() {
        let mut p = [wall_soup([50.0, 3.0, 40.0])];
        for (x, seed) in [(0.0, 1), (5.0, 2), (2.0, 3)] {
            assert!(cut_hole(&mut p, &Hole { frame: front([x, -3.0, x]), radius: 5.0, ragged: 0.6, seed, deep: None, sheet: 0.0, reach: 20.0, dent: false }));
        }
        assert!(len(p[0].open_area()) < 0.3, "{:?}", p[0].open_area());
        assert!(p[0].volume() < 50.0 * 3.0 * 40.0 * 8.0 - 300.0);
    }

    #[test]
    fn a_crater_leaves_a_solid_closed_and_thicker_behind_than_it_is_deep() {
        let mut p = [wall_soup([50.0, 12.0, 40.0])];
        let v = p[0].volume();
        assert!(cut_hole(&mut p, &Hole { frame: front([4.0, -12.0, 7.0]), radius: 9.0, ragged: 1.0, seed: 5, deep: Some(6.0), sheet: 0.0, reach: 30.0, dent: false }));
        assert!(p[0].volume() < v - 200.0 && p[0].volume() > v - 2000.0);
        assert!(len(p[0].open_area()) < 0.05, "{:?}", p[0].open_area());
        let d = ray_all(&p[0], [4.0, -50.0, 7.0], [0.0, 1.0, 0.0], 100.0);
        assert!(d.len() == 2 && (d[0] - 44.0).abs() < 0.2, "{d:?}");
        // Asked for more than the solid has, it stops short of the back.
        assert!(cut_hole(&mut p, &Hole { frame: front([-30.0, -12.0, 7.0]), radius: 9.0, ragged: 0.5, seed: 6, deep: Some(60.0), sheet: 0.0, reach: 30.0, dent: false }));
        assert_eq!(ray_all(&p[0], [-30.0, -50.0, 7.0], [0.0, 1.0, 0.0], 100.0).len(), 2);
    }

    #[test]
    fn a_hole_beside_the_mesh_changes_nothing() {
        let mut p = [wall_soup([50.0, 3.0, 40.0])];
        let was = p[0].clone();
        assert!(!cut_hole(&mut p, &Hole { frame: front([400.0, -3.0, 0.0]), radius: 5.0, ragged: 1.0, seed: 9, deep: None, sheet: 0.0, reach: 20.0, dent: false }));
        assert_eq!(p[0], was);
    }

    #[test]
    fn a_sheet_with_no_back_shows_a_folded_edge() {
        let mut s = wall_soup([50.0, 3.0, 40.0]);
        // Only the face towards -y.
        let keep: Vec<[u32; 3]> = s.tris.iter().copied().filter(|t| s.vertex(t[0])[4] < -0.5).collect();
        s.tags.truncate(keep.len());
        s.tris = keep;
        let mut p = [s];
        cut_hole(&mut p, &Hole { frame: front([0.0, -3.0, 0.0]), radius: 8.0, ragged: 0.0, seed: 1, deep: None, sheet: 1.5, reach: 20.0, dent: false });
        let deep = p[0].tris.iter().flatten().map(|&i| p[0].pos(i)[1]).fold(f32::NEG_INFINITY, f32::max);
        assert!((deep + 1.5).abs() < 1e-3, "{deep}");
    }

    /// The corners and patches of a grid over x -50..50, z -40..40, ten units a square.
    fn grid(gone: &[(u32, u32)]) -> (Frame, Vec<V2>, Vec<Patch>) {
        let f = front([0.0, 0.0, 0.0]);
        let corners = (0..9).flat_map(|j| (0..11).map(move |i| [i as f32 * 10.0 - 50.0, j as f32 * 10.0 - 40.0])).collect();
        let is = |i: i32, j: i32| gone.contains(&(i as u32, j as u32));
        let patches = gone
            .iter()
            .map(|&(i, j)| {
                let c = |a: u32, b: u32| (j + b) * 11 + i + a;
                let (x, y) = (i as i32, j as i32);
                Patch { corners: [c(0, 0), c(1, 0), c(1, 1), c(0, 1)], open: [!is(x, y - 1), !is(x + 1, y), !is(x, y + 1), !is(x - 1, y)] }
            })
            .collect();
        (f, corners, patches)
    }

    #[test]
    fn patches_out_of_a_wall_and_the_piece_they_make_add_up_to_it() {
        let wall = wall_soup([50.0, 3.0, 40.0]);
        let (f, c, p) = grid(&[(3, 3), (4, 3), (4, 4), (7, 1)]);
        let left = cut_patches(std::slice::from_ref(&wall), &f, &c, &p, Depth::Through, 0.0, false);
        let piece = cut_patches(std::slice::from_ref(&wall), &f, &c, &p, Depth::Through, 0.0, true);
        assert!((piece[0].volume() - 4.0 * 600.0).abs() < 1.0, "{}", piece[0].volume());
        assert!((left[0].volume() + piece[0].volume() - wall.volume()).abs() < 1.0);
        assert!(len(left[0].open_area()) < 0.05 && len(piece[0].open_area()) < 0.05);
        assert!(ray_all(&left[0], [-15.0, -50.0, -5.0], [0.0, 1.0, 0.0], 100.0).is_empty());
    }

    #[test]
    fn a_skin_opens_the_near_side_of_a_hollow_thing_alone() {
        let shell = wall_soup([50.0, 30.0, 40.0]);
        let (f, c, p) = grid(&[(3, 3), (4, 3)]);
        let left = cut_patches(std::slice::from_ref(&shell), &f, &c, &p, Depth::Skin(4.0), 0.0, false);
        let d = ray_all(&left[0], [-10.0, -90.0, -5.0], [0.0, 1.0, 0.0], 200.0);
        assert!(d.len() == 1 && (d[0] - 120.0).abs() < 1e-2, "the far side alone: {d:?}");
    }

    #[test]
    fn collision_without_normals_is_cut_the_same_way() {
        let (v, t) = box_mesh([50.0, 3.0, 40.0]);
        let s = Soup::positions(&v, &t, vec![9; t.len()]);
        let (f, c, p) = grid(&[(3, 3), (4, 3), (3, 4)]);
        let mut left = cut_patches(std::slice::from_ref(&s), &f, &c, &p, Depth::Through, 0.0, false);
        assert!((left[0].volume() - (48_000.0 - 1800.0)).abs() < 1.0, "{}", left[0].volume());
        assert!(left[0].tags.iter().all(|&t| t == 9) && left[0].tags.len() == left[0].tris.len());
        let n = left[0].vertex_count();
        left[0].compact();
        assert!(left[0].vertex_count() <= n && (left[0].volume() - 46_200.0).abs() < 1.0);
    }
}
