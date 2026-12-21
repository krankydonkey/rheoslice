// SPDX-License-Identifier: AGPL-3.0-or-later
//! Units, ids and geometry primitives shared by every rheoslice crate.
//!
//! - [`units`]: `f64` newtypes for physical quantities, with only dimensionally
//!   correct arithmetic (architecture §1, principle 3).
//! - [`geom`]: integer (nanometre) points for robust polygon work, `f64` vectors for
//!   toolpaths, and polyline utilities (length, resampling, curvature).

pub mod geom;
pub mod units;
