//! Closed shapes of lines, arcs and conics: the panels' frames and lines in every door style,
//! with what the drawing, the flutes and the model need of them. Nothing here calls SolidCraft.

use std::f64::consts::TAU;

pub type P = [f64; 2];

/// SolidCraft's conic `rho` for a quarter ellipse (weight cos 45°: rho = w / (1 + w) = √2 − 1).
pub const QUARTER_ELLIPSE_RHO: f64 = std::f64::consts::SQRT_2 - 1.0;

/// An axis-aligned rectangle, corners (x0, y0) and (x1, y1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

impl Rect {
    pub fn centred(cx: f64, cy: f64, w: f64, h: f64) -> Rect {
        Rect { x0: cx - w / 2.0, y0: cy - h / 2.0, x1: cx + w / 2.0, y1: cy + h / 2.0 }
    }
    /// Its corners, counter-clockwise from (x0, y0).
    pub fn corners(&self) -> [P; 4] {
        [[self.x0, self.y0], [self.x1, self.y0], [self.x1, self.y1], [self.x0, self.y1]]
    }
    pub fn width(&self) -> f64 {
        self.x1 - self.x0
    }
    pub fn height(&self) -> f64 {
        self.y1 - self.y0
    }
    pub fn centre(&self) -> P {
        [(self.x0 + self.x1) / 2.0, (self.y0 + self.y1) / 2.0]
    }
}

/// One piece of a shape's outline, from its start to its end.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Piece {
    Line {
        from: P,
        to: P,
    },
    /// An arc about `center`, counter-clockwise from `from` to `to`, or clockwise when `cw`.
    Arc {
        center: P,
        from: P,
        to: P,
        cw: bool,
    },
    /// A rational quadratic Bézier as SolidCraft's conic: its apex's weight is rho / (1 − rho).
    Conic {
        from: P,
        apex: P,
        to: P,
        rho: f64,
    },
}

fn dist(a: P, b: P) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

impl Piece {
    pub fn start(&self) -> P {
        match *self {
            Piece::Line { from, .. } | Piece::Arc { from, .. } | Piece::Conic { from, .. } => from,
        }
    }
    pub fn end(&self) -> P {
        match *self {
            Piece::Line { to, .. } | Piece::Arc { to, .. } | Piece::Conic { to, .. } => to,
        }
    }
    pub fn is_line(&self) -> bool {
        matches!(self, Piece::Line { .. })
    }
    /// An arc's start and end angles, the end past the start the way it turns.
    fn angles(center: P, from: P, to: P, cw: bool) -> (f64, f64) {
        let a0 = (from[1] - center[1]).atan2(from[0] - center[0]);
        let mut a1 = (to[1] - center[1]).atan2(to[0] - center[0]);
        if cw {
            while a1 >= a0 {
                a1 -= TAU;
            }
        } else {
            while a1 <= a0 {
                a1 += TAU;
            }
        }
        (a0, a1)
    }
    /// The point `t` of the way along it (0 its start, 1 its end; by angle along an arc).
    pub fn at(&self, t: f64) -> P {
        match *self {
            Piece::Line { from, to } => [from[0] + t * (to[0] - from[0]), from[1] + t * (to[1] - from[1])],
            Piece::Arc { center, from, to, cw } => {
                let (a0, a1) = Self::angles(center, from, to, cw);
                let (r, a) = (dist(center, from), a0 + t * (a1 - a0));
                [center[0] + r * a.cos(), center[1] + r * a.sin()]
            }
            Piece::Conic { from, apex, to, rho } => {
                let w = rho / (1.0 - rho);
                let (b0, b1, b2) = ((1.0 - t).powi(2), 2.0 * t * (1.0 - t) * w, t * t);
                let d = b0 + b1 + b2;
                [(b0 * from[0] + b1 * apex[0] + b2 * to[0]) / d, (b0 * from[1] + b1 * apex[1] + b2 * to[1]) / d]
            }
        }
    }
    /// Its middle: where a pick finds it, and an arc's through point.
    pub fn middle(&self) -> P {
        self.at(0.5)
    }
    /// Points along it from its start to its end, its ends exact: close enough (well under a
    /// thousandth of a millimetre off a door's curves) to clip the flutes to it.
    fn points(&self) -> Vec<P> {
        let n = match self {
            Piece::Line { .. } => 1,
            Piece::Arc { center, from, to, cw } => {
                let (a0, a1) = Self::angles(*center, *from, *to, *cw);
                ((a1 - a0).abs() / 0.25f64.to_radians()).ceil().max(16.0) as usize
            }
            Piece::Conic { .. } => 720,
        };
        let mut v: Vec<P> = (0..=n).map(|i| self.at(i as f64 / n as f64)).collect();
        v[0] = self.start();
        v[n] = self.end();
        v
    }
    /// Points that bound it: an arc's ends and its circle's extremes along the way.
    fn extremes(&self) -> Vec<P> {
        match *self {
            Piece::Arc { center, from, to, cw } => {
                let (a0, a1) = Self::angles(center, from, to, cw);
                let (lo, hi, r) = (a0.min(a1), a0.max(a1), dist(center, from));
                let mut v = vec![from, to];
                let mut k = (lo / (TAU / 4.0)).ceil();
                while k * TAU / 4.0 <= hi {
                    let a = k * TAU / 4.0;
                    v.push([center[0] + r * a.cos(), center[1] + r * a.sin()]);
                    k += 1.0;
                }
                v
            }
            _ => self.points(),
        }
    }
    fn mirrored_y(&self, yc: f64) -> Piece {
        let m = |p: P| [p[0], 2.0 * yc - p[1]];
        match *self {
            Piece::Line { from, to } => Piece::Line { from: m(from), to: m(to) },
            Piece::Arc { center, from, to, cw } => Piece::Arc { center: m(center), from: m(from), to: m(to), cw: !cw },
            Piece::Conic { from, apex, to, rho } => Piece::Conic { from: m(from), apex: m(apex), to: m(to), rho },
        }
    }
    fn reversed(&self) -> Piece {
        match *self {
            Piece::Line { from, to } => Piece::Line { from: to, to: from },
            Piece::Arc { center, from, to, cw } => Piece::Arc { center, from: to, to: from, cw: !cw },
            Piece::Conic { from, apex, to, rho } => Piece::Conic { from: to, apex, to: from, rho },
        }
    }
    #[cfg(test)]
    fn translated(&self, dx: f64, dy: f64) -> Piece {
        let t = |p: P| [p[0] + dx, p[1] + dy];
        match *self {
            Piece::Line { from, to } => Piece::Line { from: t(from), to: t(to) },
            Piece::Arc { center, from, to, cw } => Piece::Arc { center: t(center), from: t(from), to: t(to), cw },
            Piece::Conic { from, apex, to, rho } => Piece::Conic { from: t(from), apex: t(apex), to: t(to), rho },
        }
    }
}

/// How a shape is drawn: runs of lines as one polyline each, and each curve on its own.
#[derive(Debug, Clone, PartialEq)]
pub enum Run {
    Lines { points: Vec<P>, closed: bool },
    Curve(Piece),
}

impl Run {
    /// The sketch curves it makes.
    pub fn curves(&self) -> usize {
        match self {
            Run::Lines { points, closed } => points.len() - usize::from(!closed),
            Run::Curve(_) => 1,
        }
    }
}

/// A closed shape: its pieces end to end, counter-clockwise round it.
#[derive(Debug, Clone, PartialEq)]
pub struct Shape {
    pub pieces: Vec<Piece>,
}

impl Shape {
    pub fn rect(r: &Rect) -> Shape {
        let c = r.corners();
        Shape { pieces: (0..4).map(|i| Piece::Line { from: c[i], to: c[(i + 1) % 4] }).collect() }
    }

    /// The box round it.
    pub fn bbox(&self) -> Rect {
        let mut b = Rect { x0: f64::INFINITY, y0: f64::INFINITY, x1: f64::NEG_INFINITY, y1: f64::NEG_INFINITY };
        for p in self.pieces.iter().flat_map(Piece::extremes) {
            b = Rect { x0: b.x0.min(p[0]), y0: b.y0.min(p[1]), x1: b.x1.max(p[0]), y1: b.y1.max(p[1]) };
        }
        b
    }

    #[cfg(test)]
    pub fn translated(&self, dx: f64, dy: f64) -> Shape {
        Shape { pieces: self.pieces.iter().map(|p| p.translated(dx, dy)).collect() }
    }

    /// Where the line `axis` = `v` (axis 0: x, a vertical line; 1: y, across) crosses it: the
    /// lowest and highest of the other coordinate. Every door style's shape meets such a line in
    /// one stretch, so that is the stretch inside it.
    pub fn span(&self, axis: usize, v: f64) -> Option<(f64, f64)> {
        const EPS: f64 = 1e-9;
        let o = 1 - axis;
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for pts in self.pieces.iter().map(|p| p.points()) {
            for w in pts.windows(2) {
                let (a, b) = (w[0], w[1]);
                let (ka, kb) = (a[axis] - v, b[axis] - v);
                if ka.abs() <= EPS && kb.abs() <= EPS {
                    lo = lo.min(a[o]).min(b[o]);
                    hi = hi.max(a[o]).max(b[o]);
                } else if (ka <= EPS && kb >= -EPS) || (ka >= -EPS && kb <= EPS) {
                    let t = (ka / (ka - kb)).clamp(0.0, 1.0);
                    let c = a[o] + t * (b[o] - a[o]);
                    lo = lo.min(c);
                    hi = hi.max(c);
                }
            }
        }
        (hi - lo > EPS).then_some((lo, hi))
    }

    /// How to draw it. All lines: one closed polyline. Otherwise starting after a curve, so no
    /// run of lines wraps round the start.
    pub fn runs(&self) -> Vec<Run> {
        if self.pieces.iter().all(Piece::is_line) {
            return vec![Run::Lines { points: self.pieces.iter().map(Piece::start).collect(), closed: true }];
        }
        let n = self.pieces.len();
        let first = self.pieces.iter().position(|p| !p.is_line()).map_or(0, |i| (i + 1) % n);
        let mut out = Vec::new();
        let mut line: Vec<P> = Vec::new();
        for k in 0..n {
            let p = self.pieces[(first + k) % n];
            if p.is_line() {
                if line.is_empty() {
                    line.push(p.start());
                }
                line.push(p.end());
            } else {
                if !line.is_empty() {
                    out.push(Run::Lines { points: std::mem::take(&mut line), closed: false });
                }
                out.push(Run::Curve(p));
            }
        }
        if !line.is_empty() {
            out.push(Run::Lines { points: line, closed: false });
        }
        out
    }

    /// The sketch curves drawing it makes.
    pub fn curves(&self) -> usize {
        self.runs().iter().map(Run::curves).sum()
    }
}

/// The top of a panel: its outline from the right side's top, round to the left side's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Top {
    Flat,
    /// An arch rising `rise` from its ends to its peak at the box's top, its ends `shoulder` in from
    /// the sides (a ledge between: Cathedral; none: Arched).
    Arch {
        rise: f64,
        shoulder: f64,
    },
    /// A notch of this radius cut round each corner, centred on it (Corner Radius).
    Notch {
        radius: f64,
    },
}

/// A panel's outline: its box with its top and bottom shaped, or an ellipse in the box.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Outline {
    Ends { top: Top, bottom: Top },
    Ellipse,
}

/// Why a shape can't be made.
pub type Why = String;

/// The top's pieces for the box `b` with its outline moved `d` inwards: from the right side to
/// the left, counter-clockwise.
fn top_pieces(top: Top, b: &Rect, d: f64) -> Result<Vec<Piece>, Why> {
    let (xr, xl, cx) = (b.x1 - d, b.x0 + d, (b.x0 + b.x1) / 2.0);
    Ok(match top {
        Top::Flat => vec![Piece::Line { from: [xr, b.y1 - d], to: [xl, b.y1 - d] }],
        Top::Arch { rise, shoulder } => {
            let chord = b.width() - 2.0 * shoulder;
            if rise <= 0.0 {
                return Err("the arch must rise: its ends' rail wider than the rail at its peak".into());
            }
            if chord <= 0.0 {
                return Err("the shoulders leave no room for the arch".into());
            }
            if rise > chord / 2.0 + 1e-9 {
                return Err(format!("the arch rises more than half its width ({:.1} mm): no more than a half circle", chord / 2.0));
            }
            // The arch's circle through its ends and peak, then moved d inwards.
            let big = (chord * chord / 4.0 + rise * rise) / (2.0 * rise);
            let (oy, r) = (b.y1 - big, big - d);
            if r <= 0.0 {
                return Err("leaves no arch inside".into());
            }
            let center = [cx, oy];
            let ledge = b.y1 - rise - d;
            let dy = ledge - oy;
            let xa = (shoulder > 0.0 && r > dy.abs()).then(|| cx + (r * r - dy * dy).sqrt());
            match xa {
                // The arch meets the shoulders' ledge, which runs to the sides.
                Some(xa) if xa < xr => {
                    let xb = 2.0 * cx - xa;
                    let mut v = Vec::new();
                    if xr - xa > 1e-9 {
                        v.push(Piece::Line { from: [xr, ledge], to: [xa, ledge] });
                    }
                    v.push(Piece::Arc { center, from: [xa, ledge], to: [xb, ledge], cw: false });
                    if xb - xl > 1e-9 {
                        v.push(Piece::Line { from: [xb, ledge], to: [xl, ledge] });
                    }
                    v
                }
                // The arch meets the sides.
                _ => {
                    let q = r * r - (xr - cx) * (xr - cx);
                    if q <= 0.0 {
                        return Err("leaves no arch inside".into());
                    }
                    let y = oy + q.sqrt();
                    vec![Piece::Arc { center, from: [xr, y], to: [xl, y], cw: false }]
                }
            }
        }
        Top::Notch { radius } => {
            if radius <= 0.0 {
                return Err("the corner radius must be greater than zero".into());
            }
            // Each notch's arc moved d inwards: radius + d about the corner, meeting the sides
            // moved d in.
            let s = ((radius + d).powi(2) - d * d).sqrt();
            if b.x0 + s >= b.x1 - s {
                return Err("the corner notches meet across the panel".into());
            }
            vec![
                Piece::Arc { center: [b.x1, b.y1], from: [xr, b.y1 - s], to: [b.x1 - s, b.y1 - d], cw: true },
                Piece::Line { from: [b.x1 - s, b.y1 - d], to: [b.x0 + s, b.y1 - d] },
                Piece::Arc { center: [b.x0, b.y1], from: [b.x0 + s, b.y1 - d], to: [xl, b.y1 - s], cw: true },
            ]
        }
    })
}

/// The outline in the box `b`, moved `d` inwards: its sides and ends `d` in, its arcs about the
/// same centres (sharp where pieces meet, as the gadget draws it). An ellipse's half-axes are each
/// `d` shorter (the gadget's oval panel line).
pub fn outline(o: Outline, b: &Rect, d: f64) -> Result<Shape, Why> {
    if b.width() <= 2.0 * d || b.height() <= 2.0 * d {
        return Err("leaves no room inside".into());
    }
    let (top, bottom) = match o {
        Outline::Ellipse => {
            let ([cx, cy], a, e) = (b.centre(), b.width() / 2.0 - d, b.height() / 2.0 - d);
            let pts = [[cx + a, cy], [cx, cy + e], [cx - a, cy], [cx, cy - e]];
            let apex = [[cx + a, cy + e], [cx - a, cy + e], [cx - a, cy - e], [cx + a, cy - e]];
            let pieces = (0..4).map(|i| Piece::Conic { from: pts[i], apex: apex[i], to: pts[(i + 1) % 4], rho: QUARTER_ELLIPSE_RHO }).collect();
            return Ok(Shape { pieces });
        }
        Outline::Ends { top, bottom } => (top, bottom),
    };
    let up = top_pieces(top, b, d)?;
    // The bottom: the top's shape for the box turned upside down, then back, run left to right.
    let yc = (b.y0 + b.y1) / 2.0;
    let down: Vec<Piece> = top_pieces(bottom, b, d)?.iter().rev().map(|p| p.mirrored_y(yc).reversed()).collect();
    let (Some(bl), Some(br), Some(tr), Some(tl)) =
        (down.first().map(Piece::start), down.last().map(Piece::end), up.first().map(Piece::start), up.last().map(Piece::end))
    else {
        return Err("has no outline".into());
    };
    if tr[1] - br[1] <= 1e-9 || tl[1] - bl[1] <= 1e-9 {
        return Err("leaves the panel no sides: its top and bottom meet".into());
    }
    let mut pieces = down;
    pieces.push(Piece::Line { from: br, to: tr });
    pieces.extend(up);
    pieces.push(Piece::Line { from: tl, to: bl });
    Ok(Shape { pieces })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() < tol
    }

    fn closed(s: &Shape) -> bool {
        let n = s.pieces.len();
        (0..n).all(|i| dist(s.pieces[i].end(), s.pieces[(i + 1) % n].start()) < 1e-9)
    }

    /// Twice its area by the shoelace sum over its points: positive counter-clockwise.
    fn area(s: &Shape) -> f64 {
        let pts: Vec<P> = s
            .pieces
            .iter()
            .flat_map(|p| {
                let mut v = p.points();
                v.pop();
                v
            })
            .collect();
        (0..pts.len())
            .map(|i| {
                let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
                a[0] * b[1] - b[0] * a[1]
            })
            .sum::<f64>()
            / 2.0
    }

    const B: Rect = Rect { x0: 0.0, y0: 0.0, x1: 100.0, y1: 200.0 };
    const FLAT: Outline = Outline::Ends { top: Top::Flat, bottom: Top::Flat };

    #[test]
    fn a_flat_outline_is_its_box() {
        let s = outline(FLAT, &B, 10.0).unwrap();
        assert_eq!(s.pieces.len(), 4);
        assert_eq!(s.bbox(), Rect { x0: 10.0, y0: 10.0, x1: 90.0, y1: 190.0 });
        assert!(closed(&s) && near(area(&s), 80.0 * 180.0, 1e-6));
        assert_eq!(s.runs().len(), 1);
        assert_eq!(s.curves(), 4);
    }

    #[test]
    fn a_cathedral_top_has_shoulders_and_an_arch_to_the_peak() {
        // Chord 60, rise 20: radius (900 + 400) / 40 = 32.5, centre 32.5 below the top.
        let o = Outline::Ends { top: Top::Arch { rise: 20.0, shoulder: 20.0 }, bottom: Top::Flat };
        let s = outline(o, &B, 0.0).unwrap();
        assert!(closed(&s));
        let arc = s.pieces.iter().find(|p| !p.is_line()).unwrap();
        assert!(near(arc.start()[0], 80.0, 1e-9) && near(arc.start()[1], 180.0, 1e-9));
        assert!(near(arc.middle()[1], 200.0, 1e-9) && near(arc.middle()[0], 50.0, 1e-9));
        assert!(area(&s) > 100.0 * 180.0 && area(&s) < 100.0 * 200.0);
        // Moved 10 in: the arch's radius 10 less, the ledge 10 lower, its peak 10 lower.
        let i = outline(o, &B, 10.0).unwrap();
        let arc = i.pieces.iter().find(|p| !p.is_line()).unwrap();
        assert!(near(arc.middle()[1], 190.0, 1e-9) && near(arc.start()[1], 170.0, 1e-9));
        let Piece::Arc { center, from, .. } = *arc else { panic!() };
        assert!(near(dist(center, from), 22.5, 1e-9));
        // Drawn as a polyline of five lines and the arc.
        assert_eq!(i.runs().len(), 2);
        assert_eq!(i.curves(), 6);
    }

    #[test]
    fn a_double_cathedral_is_the_same_both_ends() {
        let t = Top::Arch { rise: 20.0, shoulder: 20.0 };
        let s = outline(Outline::Ends { top: t, bottom: t }, &B, 5.0).unwrap();
        assert!(closed(&s) && area(&s) > 0.0);
        let b = s.bbox();
        assert!(near(b.y0, 5.0, 1e-6) && near(b.y1, 195.0, 1e-6));
        assert_eq!(s.pieces.iter().filter(|p| !p.is_line()).count(), 2);
        // Each arc and ledge run counter-clockwise round it, the bottom arc too.
        let low = s.pieces.iter().find(|p| !p.is_line() && p.middle()[1] < 100.0).unwrap();
        assert!(low.start()[0] < low.end()[0]);
    }

    #[test]
    fn an_arched_top_meets_the_sides() {
        let o = Outline::Ends { top: Top::Arch { rise: 30.0, shoulder: 0.0 }, bottom: Top::Flat };
        let s = outline(o, &B, 0.0).unwrap();
        assert_eq!(s.pieces.len(), 4);
        let arc = s.pieces[2];
        assert!(near(arc.start()[0], 100.0, 1e-9) && near(arc.start()[1], 170.0, 1e-9) && near(arc.end()[0], 0.0, 1e-9));
        let i = outline(o, &B, 10.0).unwrap();
        let arc = i.pieces[2];
        assert!(near(arc.start()[0], 90.0, 1e-9) && near(arc.middle()[1], 190.0, 1e-9));
        assert!(
            outline(Outline::Ends { top: Top::Arch { rise: 60.0, shoulder: 0.0 }, bottom: Top::Flat }, &B, 0.0).is_err(),
            "more than a half circle"
        );
    }

    #[test]
    fn corner_notches_are_arcs_round_the_corners() {
        let o = Outline::Ends { top: Top::Notch { radius: 20.0 }, bottom: Top::Notch { radius: 20.0 } };
        let s = outline(o, &B, 0.0).unwrap();
        assert!(closed(&s) && near(area(&s), 100.0 * 200.0 - std::f64::consts::PI * 400.0, 1.0));
        assert_eq!(s.pieces.len(), 8);
        // Moved in: the sides in, each notch about the same corner, its radius the longer.
        let i = outline(o, &B, 6.0).unwrap();
        let Piece::Arc { center, from, .. } = i.pieces[4] else { panic!("{:?}", i.pieces[4]) };
        assert_eq!(center, [100.0, 200.0]);
        assert!(near(dist(center, from), 26.0, 1e-9) && near(from[0], 94.0, 1e-9));
        assert!(outline(Outline::Ends { top: Top::Notch { radius: 50.0 }, bottom: Top::Flat }, &B, 0.0).is_err());
    }

    #[test]
    fn an_oval_is_four_quarter_ellipses() {
        let s = outline(Outline::Ellipse, &B, 10.0).unwrap();
        assert!(closed(&s));
        assert!(near(area(&s), std::f64::consts::PI * 40.0 * 90.0, 1.0));
        // On the ellipse at 45°: (a cos, b sin).
        let m = s.pieces[0].middle();
        assert!(near(((m[0] - 50.0) / 40.0).powi(2) + ((m[1] - 100.0) / 90.0).powi(2), 1.0, 1e-9));
        assert_eq!(s.curves(), 4);
    }

    #[test]
    fn a_line_across_a_shape_meets_it_in_one_stretch() {
        let o = Outline::Ends { top: Top::Arch { rise: 20.0, shoulder: 20.0 }, bottom: Top::Flat };
        let s = outline(o, &B, 0.0).unwrap();
        let (lo, hi) = s.span(0, 50.0).unwrap();
        assert!(lo == 0.0 && near(hi, 200.0, 1e-3));
        assert_eq!(s.span(0, 10.0), Some((0.0, 180.0)), "under the shoulder");
        let (lo, hi) = s.span(1, 190.0).unwrap();
        assert!(near(lo + hi, 100.0, 1e-6) && hi < 80.0, "across the arch");
        assert_eq!(s.span(0, 120.0), None);
        let e = outline(Outline::Ellipse, &B, 0.0).unwrap();
        let (lo, hi) = e.span(1, 100.0).unwrap();
        assert!(near(lo, 0.0, 1e-6) && near(hi, 100.0, 1e-6));
        let (lo, hi) = e.span(0, 50.0 + 25.0).unwrap();
        let half = 100.0 * (1.0f64 - 0.25).sqrt();
        assert!(near(lo, 100.0 - half, 1e-3) && near(hi, 100.0 + half, 1e-3));
    }

    #[test]
    fn runs_start_after_a_curve() {
        let o = Outline::Ends { top: Top::Notch { radius: 20.0 }, bottom: Top::Notch { radius: 20.0 } };
        let r = outline(o, &B, 0.0).unwrap().runs();
        assert_eq!(r.len(), 8);
        assert!(r.iter().filter(|r| matches!(r, Run::Lines { .. })).all(|r| r.curves() == 1));
    }
}
