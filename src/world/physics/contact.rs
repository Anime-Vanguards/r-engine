use glam::Vec3;
use super::{body::Bodies, broad::Pair, collide::{Manifold, Pose}};

#[derive(Clone, Copy)]
#[doc(hidden)]
pub struct Material {
    wf: f32,
    we: f32,
    fw: f32,
    ew: f32,
}
impl Material {
    pub fn from_properties(p: [f32; 6]) -> Self {
        let finite = |v: f32| if v.is_finite() { v } else { 0.0 };
        let (f, e, fw, ew) = (finite(p[1]), finite(p[2]), finite(p[3]), finite(p[4]));
        Self { wf: fw * f, we: ew * e, fw, ew }
    }

    #[inline(always)]
    pub fn combine(self, b: Self) -> (f32, f32) {
        // Studio 0.747 material grid: 150 coefficient/weight pairs, including two zero weights.
        let fw = self.fw + b.fw;
        let ew = self.ew + b.ew;
        (
            if fw > 0.0 { (self.wf + b.wf) / fw } else { 0.0 },
            if ew > 0.0 { (self.we + b.we) / ew } else { 0.0 },
        )
    }
}

#[derive(Clone, Copy, Default)]
#[doc(hidden)]
pub struct Impulse {
    #[doc(hidden)]
    pub feature: u32,
    #[doc(hidden)]
    pub normal: f32,
    #[doc(hidden)]
    pub tangent: Vec3,
}

#[derive(Clone, Copy, Default)]
#[doc(hidden)]
pub struct Cache {
    #[doc(hidden)]
    pub normal: Vec3,
    #[doc(hidden)]
    pub points: [Impulse; 4],
    anchors: [[Vec3; 2]; 4],
    #[doc(hidden)]
    pub len: usize,
}

impl Cache {
    pub fn refresh(&mut self, manifold: &Manifold, a: &Pose, b: &Pose, slop: f32) {
        let points = &manifold.points[..manifold.len as usize];
        let (ra, rb) = (a.rot.transpose(), b.rot.transpose());
        let mut anchors = [[Vec3::ZERO; 2]; 4];
        for (pair, p) in anchors.iter_mut().zip(points) {
            let half_depth = manifold.normal * (0.5 * p.depth);
            // The narrowphase gives the midpoint between the two surface witnesses.
            *pair = [ra * ((p.pos - a.pos) + half_depth), rb * ((p.pos - b.pos) - half_depth)];
        }
        let compatible = self.len != 0 && self.normal.dot(manifold.normal) >= 0.9;
        let ordered = compatible && self.len == points.len() && points.iter().zip(&self.points).all(|(p, prior)| p.id == prior.feature);
        if !ordered {
            let old = self.points;
            let mut used = [false; 4];
            let mut matched = [false; 4];
            for (i, p) in points.iter().enumerate() {
                self.points[i] = Impulse { feature: p.id, ..Default::default() };
                if compatible && let Some(j) = (0..self.len).find(|&j| !used[j] && old[j].feature == p.id) {
                    self.points[i] = old[j];
                    used[j] = true;
                    matched[i] = true;
                }
            }
            if compatible && matched[..points.len()].contains(&false) && used[..self.len].contains(&false) {
                // A flush edge can change feature classification under a tiny rotation. Limit fallback
                // to the overlap slop and a quarter of the closest corner spacing, on both surfaces.
                let mut radius2 = slop * slop;
                for (i, p) in points.iter().enumerate() {
                    for other in &points[..i] { radius2 = radius2.min(p.pos.distance_squared(other.pos) * 0.0625); }
                }
                loop {
                    let mut nearest = None;
                    let mut best = radius2;
                    for (i, now) in anchors[..points.len()].iter().enumerate().filter(|(i, _)| !matched[*i]) {
                        for (j, prior) in self.anchors[..self.len].iter().enumerate().filter(|(j, _)| !used[*j]) {
                            let distance = now[0].distance_squared(prior[0]).max(now[1].distance_squared(prior[1]));
                            if distance <= radius2 && (nearest.is_none() || distance < best) { nearest = Some((i, j)); best = distance; }
                        }
                    }
                    let Some((i, j)) = nearest else { break };
                    self.points[i] = Impulse { feature: points[i].id, ..old[j] };
                    used[j] = true;
                    matched[i] = true;
                }
            }
        }
        self.anchors = anchors;
        self.normal = manifold.normal;
        self.len = points.len();
    }
}

#[derive(Default)]
#[doc(hidden)]
pub struct Contacts {
    #[doc(hidden)]
    pub current: Vec<(Pair, Cache)>,
    previous: Vec<(Pair, Cache)>,
    invalid: Vec<bool>,
    touched: Vec<usize>,
}

impl Contacts {
    pub fn pairs(&mut self, pairs: &[Pair]) {
        if pairs.len() == self.current.len() && pairs.iter().zip(&self.current).all(|(p, (c, _))| *p == *c) {
            return;
        }
        std::mem::swap(&mut self.current, &mut self.previous);
        self.current.clear();
        self.current.reserve(pairs.len());
        let mut i = 0;
        let prev_len = self.previous.len();
        for &pair in pairs {
            while i < prev_len && self.previous[i].0 < pair { i += 1; }
            let cache = if i < prev_len && self.previous[i].0 == pair {
                self.previous[i].1
            } else {
                Cache::default()
            };
            self.current.push((pair, cache));
        }
    }

    /// Drops the contacts of bodies whose pose was written this frame.
    pub fn discard_reframed(&mut self, bodies: &Bodies) {
        let dropped = |shape: usize| bodies.meta[bodies.shapes[shape].body].reframe;
        self.current.retain(|(pair, _)| !dropped(pair.0) && !dropped(pair.1));
        self.previous.clear();
    }

    pub fn invalidate(&mut self, shapes: std::ops::Range<usize>) {
        if shapes.is_empty() || self.current.is_empty() { return; }
        if self.invalid.len() < shapes.end { self.invalid.resize(shapes.end, false); }
        for i in shapes {
            if !self.invalid[i] { self.invalid[i] = true; self.touched.push(i); }
        }
    }

    pub fn finish_edits(&mut self) {
        if self.touched.is_empty() { return; }
        let removed = |i| self.invalid.get(i).copied().unwrap_or(false);
        self.current.retain(|(pair, _)| !removed(pair.0) && !removed(pair.1));
        for i in self.touched.drain(..) { self.invalid[i] = false; }
    }
}
