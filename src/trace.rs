//! From surfaces in space to a drawing: a net of triangles is seen on a grid of points, and the
//! borders of what is seen come back as smooth vector shapes and lines of a pen.
use crate::geom::{add, len, sub};
use crate::model::P;
use std::fmt::Write;

/// A point in space: x to the right, y down, z towards the viewer.
pub type V = [f32; 3];

/// A net of points with a place of each on the unrolled surface.
pub struct Net {
    pub pts: Vec<V>,
    pub uv: Vec<P>,
    pub cols: usize,
    /// The last column joins the first one.
    pub round: bool,
    pub part: u8,
    /// Material at a place of the surface; 0 cuts a hole.
    pub paint: Box<dyn Fn(P) -> u8>,
}

/// What is seen in every point of the grid.
pub struct Seen {
    pub w: usize,
    pub h: usize,
    /// Points of the grid in one unit, and the place of its corner.
    px: f32,
    at: P,
    depth: Vec<f32>,
    pub mat: Vec<u8>,
    pub part: Vec<u8>,
    pub light: Vec<f32>,
}

/// A line that goes through the grid: closed, or with two ends that may be free.
pub struct Chain {
    pub pts: Vec<P>,
    pub closed: bool,
    /// An end that touches no other line gets thinner.
    pub free: [bool; 2],
}

fn minus(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Where a point is seen by an eye at a distance in front of zero.
pub fn flat(p: V, eye: f32) -> P {
    let s = eye / (eye - p[2]).max(eye * 0.12);
    [p[0] * s, p[1] * s]
}

impl Net {
    fn rows(&self) -> usize {
        self.pts.len() / self.cols
    }

    fn normals(&self) -> Vec<V> {
        let (rows, cols) = (self.rows(), self.cols);
        let at = |i: usize, j: usize| self.pts[i * cols + j];
        let mut out = Vec::with_capacity(self.pts.len());
        for i in 0..rows {
            for j in 0..cols {
                let (a, b) = if self.round {
                    ((j + cols - 1) % cols, (j + 1) % cols)
                } else {
                    (j.saturating_sub(1), (j + 1).min(cols - 1))
                };
                let (c, d) = (i.saturating_sub(1), (i + 1).min(rows - 1));
                let mut n = cross(minus(at(d, j), at(c, j)), minus(at(i, b), at(i, a)));
                if n.iter().map(|v| v * v).sum::<f32>() < 1e-6 {
                    // The tip, where the whole row lies in one point.
                    let k = if i == 0 { 1.min(rows - 1) } else { i - 1 };
                    n = cross(minus(at(d, j), at(c, j)), minus(at(k, b), at(k, a)));
                }
                let l = n.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-6);
                out.push(n.map(|v| v / l));
            }
        }
        out
    }

    /// Points that are not cut out.
    pub fn kept(&self) -> impl Iterator<Item = V> + '_ {
        (self.pts.iter().zip(&self.uv))
            .filter(|(_, uv)| (self.paint)(**uv) != 0)
            .map(|(p, _)| *p)
    }
}

impl Seen {
    /// Looks at the nets from a distance; `px` is the number of points in a unit.
    pub fn new(nets: &[Net], eye: f32, light: V, px: f32) -> Seen {
        let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for p in nets.iter().flat_map(|n| &n.pts) {
            let q = flat(*p, eye);
            b = [
                b[0].min(q[0]),
                b[1].min(q[1]),
                b[2].max(q[0]),
                b[3].max(q[1]),
            ];
        }
        let px = px.min(1600.0 / (b[2] - b[0]).max(b[3] - b[1]).max(1.0));
        let at = [b[0] - 3.0 / px, b[1] - 3.0 / px];
        let (w, h) = (
            ((b[2] - at[0]) * px) as usize + 4,
            ((b[3] - at[1]) * px) as usize + 4,
        );
        let mut s = Seen {
            w,
            h,
            px,
            at,
            depth: vec![f32::MIN; w * h],
            mat: vec![0; w * h],
            part: vec![0; w * h],
            light: vec![0.0; w * h],
        };
        for n in nets {
            s.look(n, eye, light);
        }
        s
    }

    fn look(&mut self, n: &Net, eye: f32, light: V) {
        let q: Vec<P> = (n.pts.iter())
            .map(|p| {
                let q = flat(*p, eye);
                [(q[0] - self.at[0]) * self.px, (q[1] - self.at[1]) * self.px]
            })
            .collect();
        let normals = n.normals();
        let (rows, cols) = (n.rows(), n.cols);
        for i in 0..rows - 1 {
            for j in 0..if n.round { cols } else { cols - 1 } {
                let (a, b) = (i * cols + j, i * cols + (j + 1) % cols);
                // Across the seam the unrolled surface goes on, it does not jump back.
                let seam = |k: usize| {
                    let mut u = n.uv[k];
                    if n.round && j + 1 == cols && k.is_multiple_of(cols) {
                        u[0] += 360.0;
                    }
                    u
                };
                for t in [[a, b, a + cols], [b, b + cols, a + cols]] {
                    self.triangle(n, &q, &normals, t, t.map(seam), eye, light);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn triangle(
        &mut self,
        n: &Net,
        q: &[P],
        normals: &[V],
        t: [usize; 3],
        uv: [P; 3],
        eye: f32,
        light: V,
    ) {
        let [a, b, c] = t.map(|k| q[k]);
        let whole = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if whole.abs() < 1e-6 {
            return;
        }
        let low = |i: usize| a[i].min(b[i]).min(c[i]);
        let high = |i: usize| a[i].max(b[i]).max(c[i]);
        let (x0, x1) = ((low(0) - 0.5).ceil().max(0.0), (high(0) - 0.5).floor());
        let (y0, y1) = ((low(1) - 0.5).ceil().max(0.0), (high(1) - 0.5).floor());
        for y in y0 as usize..(y1 + 1.0).clamp(0.0, self.h as f32) as usize {
            for x in x0 as usize..(x1 + 1.0).clamp(0.0, self.w as f32) as usize {
                let p = [x as f32 + 0.5, y as f32 + 0.5];
                let v = ((p[0] - a[0]) * (c[1] - a[1]) - (p[1] - a[1]) * (c[0] - a[0])) / whole;
                let w = ((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])) / whole;
                let u = 1.0 - v - w;
                if u < -1e-4 || v < -1e-4 || w < -1e-4 {
                    continue;
                }
                let k = [u, v, w];
                let mix = |f: &dyn Fn(usize) -> f32| (0..3).map(|i| k[i] * f(i)).sum::<f32>();
                let z = mix(&|i| n.pts[t[i]][2]);
                let at = y * self.w + x;
                if z <= self.depth[at] {
                    continue;
                }
                let m = (n.paint)([mix(&|i| uv[i][0]), mix(&|i| uv[i][1])]);
                if m == 0 {
                    continue;
                }
                let r = [0, 1, 2].map(|c| mix(&|i| normals[t[i]][c]));
                let l = (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt().max(1e-6);
                let spot = [0, 1, 2].map(|c| mix(&|i| n.pts[t[i]][c]));
                // The side that is seen always looks at the viewer.
                let to = -r[0] * spot[0] - r[1] * spot[1] + r[2] * (eye - spot[2]);
                let bright = (r[0] * light[0] + r[1] * light[1] + r[2] * light[2]) / l;
                self.depth[at] = z;
                self.mat[at] = m;
                self.part[at] = n.part;
                self.light[at] = if to < 0.0 { -bright } else { bright };
            }
        }
    }

    fn place(&self, c: usize) -> P {
        let w = self.w + 1;
        [(c % w) as f32, (c / w) as f32]
    }

    /// From points of the grid to units.
    fn units(&self, p: P) -> P {
        [p[0] / self.px + self.at[0], p[1] / self.px + self.at[1]]
    }

    /// The part of the grid taken by a material: columns and rows from and to.
    pub fn room(&self, m: u8) -> [usize; 4] {
        let mut b = [usize::MAX, usize::MAX, 0, 0];
        for (i, _) in self.mat.iter().enumerate().filter(|x| *x.1 == m) {
            let (x, y) = (i % self.w, i / self.w);
            b = [b[0].min(x), b[1].min(y), b[2].max(x + 1), b[3].max(y + 1)];
        }
        b
    }

    /// Smooth borders of the points that pass a test; holes run the other way round.
    pub fn shapes(&self, room: [usize; 4], inside: impl Fn(usize) -> bool) -> Vec<Vec<P>> {
        if room[0] >= room[2] {
            return vec![];
        }
        let (w, h) = (self.w, self.h);
        let is = |x: i64, y: i64| {
            x >= 0 && y >= 0 && x < w as i64 && y < h as i64 && inside(y as usize * w + x as usize)
        };
        // Ways out of every corner: right, down, left, up, with the shape on the right-hand side.
        let mut ways = vec![0u8; (w + 1) * (h + 1)];
        for y in room[1] as i64..room[3] as i64 {
            for x in room[0] as i64..room[2] as i64 {
                if !is(x, y) {
                    continue;
                }
                let c = |x: i64, y: i64| y as usize * (w + 1) + x as usize;
                for (near, from, way) in [
                    (is(x, y - 1), c(x, y), 1),
                    (is(x + 1, y), c(x + 1, y), 2),
                    (is(x, y + 1), c(x + 1, y + 1), 4),
                    (is(x - 1, y), c(x, y + 1), 8),
                ] {
                    if !near {
                        ways[from] |= way;
                    }
                }
            }
        }
        let step = [1i64, w as i64 + 1, -1, -(w as i64) - 1];
        let mut out = vec![];
        for start in room[1] * (w + 1)..((room[3] + 1) * (w + 1)).min(ways.len()) {
            while ways[start] != 0 {
                let mut dir = ways[start].trailing_zeros() as usize;
                let (mut c, mut pts) = (start, vec![]);
                loop {
                    ways[c] &= !(1 << dir);
                    pts.push(self.place(c));
                    c = (c as i64 + step[dir]) as usize;
                    // At a corner touched by two shapes it turns so that they stay apart.
                    let Some(d) = [1, 0, 3]
                        .map(|t| (dir + t) % 4)
                        .into_iter()
                        .find(|d| ways[c] >> d & 1 == 1)
                    else {
                        break;
                    };
                    dir = d;
                }
                if crate::geom::area(&pts).abs() > 9.0 {
                    out.push(self.finish(smooth(&pts, true), true));
                }
            }
        }
        out
    }

    /// Simplifies a smooth line and changes it to units.
    fn finish(&self, pts: Vec<P>, closed: bool) -> Vec<P> {
        thin(&pts, closed)
            .into_iter()
            .map(|i| self.units(pts[i]))
            .collect()
    }

    /// Lines inside the figure: `line` says if there is one between two neighbours.
    pub fn creases(&self, line: impl Fn(usize, usize, f32) -> bool) -> Vec<Chain> {
        let w = self.w + 1;
        let mut ways = vec![0u8; w * (self.h + 1)];
        for y in 0..self.h - 1 {
            for x in 0..self.w - 1 {
                let i = y * self.w + x;
                for (k, a, b, way) in [
                    (i + 1, y * w + x + 1, (y + 1) * w + x + 1, 2u8),
                    (i + self.w, (y + 1) * w + x, (y + 1) * w + x + 1, 1),
                ] {
                    if self.mat[i] != 0
                        && self.mat[k] != 0
                        && line(i, k, (self.depth[i] - self.depth[k]).abs())
                    {
                        ways[a] |= way;
                        ways[b] |= way << 2;
                    }
                }
            }
        }
        let step = [1i64, w as i64, -1, -(w as i64)];
        let knot: Vec<bool> = ways.iter().map(|m| m.count_ones() != 2).collect();
        // A line that ends at the outline of the figure is not free there.
        let edge = |c: usize| {
            let (x, y) = (c % w, c / w);
            (y.saturating_sub(1)..=y.min(self.h - 1)).any(|y| {
                (x.saturating_sub(1)..=x.min(self.w - 1)).any(|x| self.mat[y * self.w + x] == 0)
            })
        };
        let lone: Vec<bool> = (ways.iter().enumerate())
            .map(|(c, m)| m.count_ones() == 1 && !edge(c))
            .collect();
        let mut out = vec![];
        for pass in 0..2 {
            for start in 0..ways.len() {
                while ways[start] != 0 && (pass == 1 || knot[start]) {
                    let mut dir = ways[start].trailing_zeros() as usize;
                    let (mut c, mut pts) = (start, vec![self.place(start)]);
                    loop {
                        ways[c] &= !(1 << dir);
                        c = (c as i64 + step[dir]) as usize;
                        ways[c] &= !(1 << ((dir + 2) % 4));
                        pts.push(self.place(c));
                        if knot[c] || ways[c] == 0 {
                            break;
                        }
                        dir = ways[c].trailing_zeros() as usize;
                    }
                    let closed = c == start && pts.len() > 3 && !knot[start];
                    if closed {
                        pts.pop();
                    }
                    let free = [lone[start], lone[c]];
                    // Crumbs are not worth a line.
                    let least = match free {
                        [true, true] => 11.0,
                        [false, false] if !closed => 1.2,
                        _ => 6.0,
                    };
                    if pts.len() as f32 > least * self.px {
                        out.push(Chain {
                            pts: self.finish(smooth(&pts, closed), closed),
                            closed,
                            free,
                        });
                    }
                }
            }
        }
        out
    }
}

/// Takes the stairs of the grid away. Ends of an open line stay in place.
fn smooth(pts: &[P], closed: bool) -> Vec<P> {
    let n = pts.len();
    if n < 4 {
        return pts.to_vec();
    }
    let mut p = pts.to_vec();
    for _ in 0..16 {
        let q = p.clone();
        for i in 0..n {
            let (a, b) = if closed {
                ((i + n - 1) % n, (i + 1) % n)
            } else if i == 0 || i == n - 1 {
                continue;
            } else {
                (i - 1, i + 1)
            };
            p[i] = [0, 1].map(|k| (q[a][k] + 2.0 * q[i][k] + q[b][k]) / 4.0);
        }
    }
    p
}

/// Numbers of the points that are enough to keep the shape.
fn thin(p: &[P], closed: bool) -> Vec<usize> {
    let n = p.len();
    if n < 4 {
        return (0..n).collect();
    }
    let mut keep = vec![false; n];
    let mut todo = if closed {
        let far = (0..n)
            .max_by(|a, b| len(sub(p[*a], p[0])).total_cmp(&len(sub(p[*b], p[0]))))
            .unwrap_or(n / 2);
        keep[far] = true;
        vec![(0, far), (far, n)]
    } else {
        keep[n - 1] = true;
        vec![(0, n - 1)]
    };
    keep[0] = true;
    while let Some((a, b)) = todo.pop() {
        let (s, e) = (p[a], p[b % n]);
        let d = sub(e, s);
        let l = len(d).max(1e-6);
        let off = |q: P| {
            let r = sub(q, s);
            let t = ((r[0] * d[0] + r[1] * d[1]) / (l * l)).clamp(0.0, 1.0);
            len(sub(r, [d[0] * t, d[1] * t]))
        };
        if let Some((i, far)) = (a + 1..b)
            .map(|i| (i, off(p[i])))
            .max_by(|x, y| x.1.total_cmp(&y.1))
            .filter(|x| x.1 > 0.18)
        {
            debug_assert!(far.is_finite());
            keep[i] = true;
            todo.extend([(a, i), (i, b)]);
        }
    }
    (0..n).filter(|i| keep[*i]).collect()
}

/// Writes points as a path.
pub fn path(out: &mut String, pts: &[P], put: &dyn Fn(P) -> P) {
    for (i, p) in pts.iter().enumerate() {
        let [x, y] = put(*p);
        let _ = write!(out, "{}{x:.3} {y:.3}", if i == 0 { 'M' } else { 'L' });
    }
    out.push('Z');
}

/// The area covered by a pen that goes along a line and changes its width on the way.
pub fn ribbon(c: &Chain, width: &dyn Fn(P) -> f32) -> Vec<Vec<P>> {
    let (p, n) = (&c.pts, c.pts.len());
    if n < 2 {
        return vec![];
    }
    // Sideways direction in every point.
    let side = |i: usize| {
        let (a, b) = if c.closed {
            (p[(i + n - 1) % n], p[(i + 1) % n])
        } else {
            (p[i.saturating_sub(1)], p[(i + 1).min(n - 1)])
        };
        let d = sub(b, a);
        let l = len(d).max(1e-6);
        [-d[1] / l, d[0] / l]
    };
    let mut way = vec![0.0; n];
    for i in 1..n {
        way[i] = way[i - 1] + len(sub(p[i], p[i - 1]));
    }
    let whole = way[n - 1].max(1e-3);
    // The width follows the direction of a longer piece, so that it does not tremble.
    let trend = |i: usize| {
        let go = |back: bool| {
            let (mut k, mut long) = (i, 0.0);
            while long < 9.0 {
                let next = match (c.closed, back) {
                    (true, true) => (k + n - 1) % n,
                    (true, false) => (k + 1) % n,
                    (false, true) if k > 0 => k - 1,
                    (false, false) if k + 1 < n => k + 1,
                    _ => break,
                };
                if next == i {
                    break;
                }
                long += len(sub(p[next], p[k]));
                k = next;
            }
            p[k]
        };
        let (a, b) = (go(true), go(false));
        let d = sub(b, a);
        let l = len(d).max(1e-6);
        [-d[1] / l, d[0] / l]
    };
    let half = |i: usize| {
        let mut w = width(trend(i)) / 2.0;
        if !c.closed {
            for (free, d) in c.free.into_iter().zip([way[i], whole - way[i]]) {
                if free {
                    w *= (d / (whole * 0.6).min(16.0)).clamp(0.12, 1.0).sqrt();
                }
            }
        }
        w
    };
    let edge = |k: f32| {
        (0..n).map(move |i| {
            let (s, w) = (side(i), half(i) * k);
            add(p[i], [s[0] * w, s[1] * w])
        })
    };
    let one: Vec<P> = edge(1.0).collect();
    let mut two: Vec<P> = edge(-1.0).collect();
    two.reverse();
    if c.closed {
        return vec![one, two];
    }
    let mut out = vec![one.into_iter().chain(two).collect::<Vec<P>>()];
    // Round ends, in the same direction as the ribbon.
    let turn = crate::geom::area(&out[0]).signum();
    for i in [0, n - 1] {
        let r = half(i);
        out.push(
            (0..10)
                .map(|k| (k as f32 / 10.0 * std::f32::consts::TAU * turn).sin_cos())
                .map(|(s, k)| add(p[i], [k * r, s * r]))
                .collect(),
        );
    }
    out
}
