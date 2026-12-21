// SPDX-License-Identifier: AGPL-3.0-or-later
//! Geometry primitives.
//!
//! Two numeric worlds (architecture §1, principle 3):
//! - [`Point2i`]: integer coordinates in nanometres, for robust polygon booleans and offsets.
//! - [`Vec2`]: `f64` millimetres, for toolpaths, motion and physics.
//!
//! [`polyline`] holds the utilities toolpath code needs: length, uniform resampling and
//! signed curvature (FLOW-007, architecture §4.1).

use core::ops::{Add, AddAssign, Mul, Neg, Sub, SubAssign};

use serde::{Deserialize, Serialize};

/// Integer units per millimetre: 1 unit = 1 nm.
pub const UNITS_PER_MM: f64 = 1_000_000.0;

/// A 2D vector or point in millimetres.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Vec2 {
    /// X in mm.
    pub x: f64,
    /// Y in mm.
    pub y: f64,
}

impl Vec2 {
    /// The origin.
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    /// Creates a vector from millimetre components.
    #[must_use]
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// Dot product.
    #[must_use]
    pub fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y
    }

    /// Z component of the 3D cross product (positive when `other` is counter-clockwise from `self`).
    #[must_use]
    pub fn cross(self, other: Self) -> f64 {
        self.x * other.y - self.y * other.x
    }

    /// Euclidean length.
    #[must_use]
    pub fn length(self) -> f64 {
        self.x.hypot(self.y)
    }

    /// Distance to another point.
    #[must_use]
    pub fn distance(self, other: Self) -> f64 {
        (other - self).length()
    }

    /// Linear interpolation: `self` at `t = 0`, `other` at `t = 1`.
    #[must_use]
    pub fn lerp(self, other: Self, t: f64) -> Self {
        self + (other - self) * t
    }
}

impl Add for Vec2 {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self::new(self.x + rhs.x, self.y + rhs.y)
    }
}

impl Sub for Vec2 {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self::new(self.x - rhs.x, self.y - rhs.y)
    }
}

impl AddAssign for Vec2 {
    fn add_assign(&mut self, rhs: Self) {
        *self = *self + rhs;
    }
}

impl SubAssign for Vec2 {
    fn sub_assign(&mut self, rhs: Self) {
        *self = *self - rhs;
    }
}

impl Mul<f64> for Vec2 {
    type Output = Self;
    fn mul(self, rhs: f64) -> Self {
        Self::new(self.x * rhs, self.y * rhs)
    }
}

impl Neg for Vec2 {
    type Output = Self;
    fn neg(self) -> Self {
        Self::new(-self.x, -self.y)
    }
}

/// A 2D point in integer nanometres, for polygon operations.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Point2i {
    /// X in nm.
    pub x: i64,
    /// Y in nm.
    pub y: i64,
}

impl Point2i {
    /// Creates a point from nanometre components.
    #[must_use]
    pub const fn new(x: i64, y: i64) -> Self {
        Self { x, y }
    }

    /// Converts from millimetres, rounding to the nearest nanometre.
    ///
    /// Coordinates are expected to be within a printer's build volume; values beyond
    /// ±9.2e6 mm saturate.
    #[must_use]
    #[allow(clippy::cast_possible_truncation)] // saturating float->int casts are intended
    pub fn from_mm(p: Vec2) -> Self {
        Self::new(
            (p.x * UNITS_PER_MM).round() as i64,
            (p.y * UNITS_PER_MM).round() as i64,
        )
    }

    /// Converts to millimetres.
    #[must_use]
    #[allow(clippy::cast_precision_loss)] // nm-scale coordinates are far below 2^53
    pub fn to_mm(self) -> Vec2 {
        Vec2::new(self.x as f64 / UNITS_PER_MM, self.y as f64 / UNITS_PER_MM)
    }
}

/// Polyline utilities. A polyline is a slice of points; `closed` means the last point
/// connects back to the first (the first point is not repeated at the end).
pub mod polyline {
    use super::Vec2;

    /// Total length in mm.
    #[must_use]
    pub fn length(points: &[Vec2], closed: bool) -> f64 {
        segments(points, closed).map(|(a, b)| a.distance(b)).sum()
    }

    /// Iterates over the segments of a polyline.
    pub fn segments(points: &[Vec2], closed: bool) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
        let wrap = (closed && points.len() > 2).then(|| (points[points.len() - 1], points[0]));
        points.windows(2).map(|w| (w[0], w[1])).chain(wrap)
    }

    /// Resamples to points spaced `spacing` mm apart along the path (the last spacing
    /// absorbs the remainder). The first point is kept. For open polylines the last point
    /// is also kept.
    ///
    /// # Panics
    /// If `spacing` is not positive.
    #[must_use]
    pub fn resample(points: &[Vec2], closed: bool, spacing: f64) -> Vec<Vec2> {
        assert!(spacing > 0.0, "spacing must be positive");
        let Some(&first) = points.first() else {
            return Vec::new();
        };
        let total = length(points, closed);
        if total == 0.0 {
            return vec![first];
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let count = ((total / spacing).round() as usize).max(1);
        #[allow(clippy::cast_precision_loss)]
        let step = total / count as f64;

        let mut out = Vec::with_capacity(count + 1);
        out.push(first);
        let mut next_at = step;
        let mut walked = 0.0;
        for (a, b) in segments(points, closed) {
            let len = a.distance(b);
            while len > 0.0 && next_at <= walked + len + 1e-12 && out.len() < count {
                out.push(a.lerp(b, ((next_at - walked) / len).clamp(0.0, 1.0)));
                next_at += step;
            }
            walked += len;
        }
        if !closed {
            out.push(points[points.len() - 1]);
        }
        out
    }

    /// Signed curvature (1/mm) at every vertex. Positive means a left (counter-clockwise)
    /// turn.
    ///
    /// For each vertex the curvature is the Menger curvature of the circle through the
    /// vertex and the nearest vertices at least `window / 2` mm of path length before and
    /// after it. This is exact for vertices that lie on a circle, and the window smooths
    /// out the noise of finely tessellated input. At the ends of open polylines the nearest
    /// interior value is used.
    #[must_use]
    pub fn curvature(points: &[Vec2], closed: bool, window: f64) -> Vec<f64> {
        let n = points.len();
        if n < 3 {
            return vec![0.0; n];
        }
        let half = window / 2.0;
        let mut out = vec![0.0; n];
        let mut computed = vec![false; n];
        for i in 0..n {
            let (Some(j), Some(k)) = (
                walk(points, closed, i, half, Dir::Back),
                walk(points, closed, i, half, Dir::Forward),
            ) else {
                continue;
            };
            out[i] = menger(points[j], points[i], points[k]);
            computed[i] = true;
        }
        if !closed {
            fill_ends(&mut out, &computed);
        }
        out
    }

    #[derive(Clone, Copy)]
    enum Dir {
        Back,
        Forward,
    }

    /// Index of the first vertex at least `dist` mm of path length away from `i`.
    fn walk(points: &[Vec2], closed: bool, i: usize, dist: f64, dir: Dir) -> Option<usize> {
        let n = points.len();
        let mut idx = i;
        let mut acc = 0.0;
        // At most half the loop each way, so the two sides never cross.
        for _ in 0..(n / 2).max(1) {
            let next = match (dir, closed) {
                (Dir::Back, true) => (idx + n - 1) % n,
                (Dir::Forward, true) => (idx + 1) % n,
                (Dir::Back, false) => idx.checked_sub(1)?,
                (Dir::Forward, false) => {
                    if idx + 1 < n {
                        idx + 1
                    } else {
                        return None;
                    }
                }
            };
            acc += points[idx].distance(points[next]);
            idx = next;
            if acc >= dist {
                return Some(idx);
            }
        }
        // Too short to reach the window: use what we reached, if it's a distinct vertex.
        (idx != i).then_some(idx)
    }

    /// Signed Menger curvature of the circle through three points.
    fn menger(a: Vec2, b: Vec2, c: Vec2) -> f64 {
        let ab = a.distance(b);
        let bc = b.distance(c);
        let ca = c.distance(a);
        let denom = ab * bc * ca;
        if denom <= f64::EPSILON {
            return 0.0;
        }
        2.0 * (b - a).cross(c - a) / denom
    }

    /// Copies the nearest computed value into uncomputed slots at the ends.
    fn fill_ends(values: &mut [f64], computed: &[bool]) {
        let Some(first) = computed.iter().position(|&c| c) else {
            return;
        };
        let last = computed.iter().rposition(|&c| c).unwrap_or(first);
        for i in 0..first {
            values[i] = values[first];
        }
        for i in last + 1..values.len() {
            values[i] = values[last];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::polyline::{curvature, length, resample};
    use super::*;

    #[allow(clippy::cast_precision_loss)]
    fn circle(radius: f64, segments: usize, ccw: bool) -> Vec<Vec2> {
        (0..segments)
            .map(|i| {
                let t = std::f64::consts::TAU * i as f64 / segments as f64;
                let t = if ccw { t } else { -t };
                Vec2::new(radius * t.cos(), radius * t.sin())
            })
            .collect()
    }

    #[test]
    fn nanometre_round_trip() {
        let p = Vec2::new(123.456_789_1, -0.000_000_4);
        let q = Point2i::from_mm(p);
        assert_eq!(q, Point2i::new(123_456_789, 0));
        assert!((q.to_mm().x - 123.456_789).abs() < 1e-12);
    }

    #[test]
    fn circle_curvature_within_one_percent() {
        for &radius in &[2.0, 5.0, 20.0, 100.0] {
            for &segments in &[24, 90, 720] {
                for &ccw in &[true, false] {
                    let pts = circle(radius, segments, ccw);
                    let k = curvature(&pts, true, 1.0);
                    let expected = if ccw { 1.0 / radius } else { -1.0 / radius };
                    for &ki in &k {
                        assert!(
                            ((ki - expected) / expected).abs() < 0.01,
                            "r={radius} n={segments} ccw={ccw}: {ki} vs {expected}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn straight_line_has_zero_curvature() {
        let pts: Vec<Vec2> = (0..20).map(|i| Vec2::new(f64::from(i) * 0.3, 1.0)).collect();
        assert!(curvature(&pts, false, 1.0).iter().all(|k| k.abs() < 1e-12));
    }

    #[test]
    fn open_polyline_ends_take_nearest_interior_value() {
        let arc: Vec<Vec2> = circle(10.0, 360, true).into_iter().take(60).collect();
        let k = curvature(&arc, false, 2.0);
        assert!(k.iter().all(|ki| (ki - 0.1).abs() < 0.001), "{k:?}");
    }

    #[test]
    fn length_and_resample() {
        let square = [
            Vec2::new(0.0, 0.0),
            Vec2::new(10.0, 0.0),
            Vec2::new(10.0, 10.0),
            Vec2::new(0.0, 10.0),
        ];
        assert!((length(&square, true) - 40.0).abs() < 1e-12);
        assert!((length(&square, false) - 30.0).abs() < 1e-12);

        let closed = resample(&square, true, 1.0);
        assert_eq!(closed.len(), 40);
        assert!((closed[10].distance(Vec2::new(10.0, 0.0))) < 1e-9);

        let open = resample(&square, false, 0.7);
        assert_eq!(open.first(), Some(&square[0]));
        assert_eq!(open.last(), Some(&square[3]));
        let gaps: Vec<f64> = open.windows(2).map(|w| w[0].distance(w[1])).collect();
        assert!(gaps.iter().all(|&g| g <= 0.72), "{gaps:?}");
    }
}
