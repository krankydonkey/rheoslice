// SPDX-License-Identifier: AGPL-3.0-or-later
//! Physical quantities as `f64` newtypes.
//!
//! Each quantity supports `+`/`-` with itself, scaling by plain `f64`, and division by
//! itself (giving a dimensionless `f64`). Products and quotients between *different*
//! quantities exist only where the result is dimensionally correct, so
//! `Mm3PerS / Mm2` gives [`MmPerS`], while `Mm + Seconds` does not compile.
//!
//! Base units: millimetre, second, degree Celsius, watt. All quantities serialize as
//! plain numbers in these units.
//!
//! Dimensionally wrong arithmetic does not compile:
//!
//! ```compile_fail
//! use rheo_core::units::{Mm, Seconds};
//! let _ = Mm(1.0) + Seconds(1.0);
//! ```
//!
//! ```compile_fail
//! use rheo_core::units::{Mm3PerS, MmPerS};
//! let _: Mm3PerS = MmPerS(100.0) * 0.08; // speed times a bare number is still a speed
//! ```
//!
//! ```
//! use rheo_core::units::{Mm, Mm3PerS, MmPerS};
//! let q: Mm3PerS = Mm(0.5) * Mm(0.2) * MmPerS(100.0); // bead area × speed = flow
//! assert!((q.get() - 10.0).abs() < 1e-9);
//! ```

use core::fmt;
use core::iter::Sum;
use core::ops::{Add, AddAssign, Div, Mul, Neg, Sub, SubAssign};

use serde::{Deserialize, Serialize};

macro_rules! quantity {
    ($(#[$meta:meta])* $name:ident, $unit:literal) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub f64);

        impl $name {
            /// Zero of this quantity.
            pub const ZERO: Self = Self(0.0);
            /// Unit symbol used by `Display`.
            pub const UNIT: &'static str = $unit;

            /// Wraps a raw value expressed in this quantity's base unit.
            #[must_use]
            pub const fn new(value: f64) -> Self {
                Self(value)
            }

            /// The raw value in this quantity's base unit.
            #[must_use]
            pub const fn get(self) -> f64 {
                self.0
            }

            /// Absolute value.
            #[must_use]
            pub fn abs(self) -> Self {
                Self(self.0.abs())
            }

            /// The smaller of two values.
            #[must_use]
            pub fn min(self, other: Self) -> Self {
                Self(self.0.min(other.0))
            }

            /// The larger of two values.
            #[must_use]
            pub fn max(self, other: Self) -> Self {
                Self(self.0.max(other.0))
            }

            /// `true` if the value is neither infinite nor NaN.
            #[must_use]
            pub fn is_finite(self) -> bool {
                self.0.is_finite()
            }
        }

        impl Add for $name {
            type Output = Self;
            fn add(self, rhs: Self) -> Self {
                Self(self.0 + rhs.0)
            }
        }

        impl Sub for $name {
            type Output = Self;
            fn sub(self, rhs: Self) -> Self {
                Self(self.0 - rhs.0)
            }
        }

        impl AddAssign for $name {
            fn add_assign(&mut self, rhs: Self) {
                self.0 += rhs.0;
            }
        }

        impl SubAssign for $name {
            fn sub_assign(&mut self, rhs: Self) {
                self.0 -= rhs.0;
            }
        }

        impl Neg for $name {
            type Output = Self;
            fn neg(self) -> Self {
                Self(-self.0)
            }
        }

        impl Mul<f64> for $name {
            type Output = Self;
            fn mul(self, rhs: f64) -> Self {
                Self(self.0 * rhs)
            }
        }

        impl Mul<$name> for f64 {
            type Output = $name;
            fn mul(self, rhs: $name) -> $name {
                $name(self * rhs.0)
            }
        }

        impl Div<f64> for $name {
            type Output = Self;
            fn div(self, rhs: f64) -> Self {
                Self(self.0 / rhs)
            }
        }

        /// Ratio of two values of the same quantity (dimensionless).
        impl Div for $name {
            type Output = f64;
            fn div(self, rhs: Self) -> f64 {
                self.0 / rhs.0
            }
        }

        impl Sum for $name {
            fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
                Self(iter.map(|q| q.0).sum())
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                if let Some(precision) = f.precision() {
                    write!(f, "{:.*} {}", precision, self.0, $unit)
                } else {
                    write!(f, "{} {}", self.0, $unit)
                }
            }
        }
    };
}

/// `A * B = Out`, implemented in both operand orders when `A != B`.
macro_rules! product {
    ($a:ident * $b:ident => $out:ident) => {
        impl Mul<$b> for $a {
            type Output = $out;
            fn mul(self, rhs: $b) -> $out {
                $out(self.0 * rhs.0)
            }
        }
    };
    ($a:ident * $b:ident => $out:ident, commutative) => {
        product!($a * $b => $out);
        product!($b * $a => $out);
    };
}

/// `A / B = Out`.
macro_rules! quotient {
    ($a:ident / $b:ident => $out:ident) => {
        impl Div<$b> for $a {
            type Output = $out;
            fn div(self, rhs: $b) -> $out {
                $out(self.0 / rhs.0)
            }
        }
    };
}

quantity!(
    /// Length in millimetres.
    Mm,
    "mm"
);
quantity!(
    /// Area in square millimetres (e.g. a bead cross-section).
    Mm2,
    "mm²"
);
quantity!(
    /// Volume in cubic millimetres.
    Mm3,
    "mm³"
);
quantity!(
    /// Time in seconds.
    Seconds,
    "s"
);
quantity!(
    /// Speed in millimetres per second.
    MmPerS,
    "mm/s"
);
quantity!(
    /// Acceleration in millimetres per second squared.
    MmPerS2,
    "mm/s²"
);
quantity!(
    /// Volumetric flow rate in cubic millimetres per second.
    Mm3PerS,
    "mm³/s"
);
quantity!(
    /// Temperature in degrees Celsius.
    Celsius,
    "°C"
);
quantity!(
    /// Power in watts.
    Watts,
    "W"
);
quantity!(
    /// Frequency in hertz.
    Hertz,
    "Hz"
);

// Geometry.
product!(Mm * Mm => Mm2);
product!(Mm2 * Mm => Mm3, commutative);
quotient!(Mm2 / Mm => Mm);
quotient!(Mm3 / Mm => Mm2);
quotient!(Mm3 / Mm2 => Mm);

// Kinematics.
quotient!(Mm / Seconds => MmPerS);
quotient!(Mm / MmPerS => Seconds);
product!(MmPerS * Seconds => Mm, commutative);
quotient!(MmPerS / Seconds => MmPerS2);
quotient!(MmPerS / MmPerS2 => Seconds);
product!(MmPerS2 * Seconds => MmPerS, commutative);

// Flow.
quotient!(Mm3 / Seconds => Mm3PerS);
quotient!(Mm3 / Mm3PerS => Seconds);
product!(Mm3PerS * Seconds => Mm3, commutative);
product!(Mm2 * MmPerS => Mm3PerS, commutative);
quotient!(Mm3PerS / Mm2 => MmPerS);
quotient!(Mm3PerS / MmPerS => Mm2);

impl Celsius {
    /// Absolute temperature in kelvin, for Arrhenius-type laws.
    #[must_use]
    pub fn to_kelvin(self) -> f64 {
        self.0 + 273.15
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flow_identities() {
        let bead = Mm(0.5) * Mm(0.2);
        assert_eq!(bead, Mm2(0.5 * 0.2));
        let q: Mm3PerS = bead * MmPerS(100.0);
        assert!((q.get() - 10.0).abs() < 1e-12);
        let v: MmPerS = q / bead;
        assert!((v.get() - 100.0).abs() < 1e-12);
        let vol: Mm3 = q * Seconds(2.0);
        assert!((vol.get() - 20.0).abs() < 1e-12);
    }

    #[test]
    fn kinematic_identities() {
        let v = Mm(10.0) / Seconds(0.5);
        assert_eq!(v, MmPerS(20.0));
        let a = v / Seconds(0.01);
        assert!((a.get() - 2000.0).abs() < 1e-9);
        assert_eq!(a * Seconds(0.01), MmPerS(a.get() * 0.01));
    }

    #[test]
    fn ratios_and_scaling() {
        assert_eq!(Mm(3.0) / Mm(1.5), 2.0);
        assert_eq!(2.0 * Mm(1.5), Mm(3.0));
        assert_eq!([Mm(1.0), Mm(2.0)].into_iter().sum::<Mm>(), Mm(3.0));
    }

    #[test]
    fn display() {
        assert_eq!(format!("{:.1}", MmPerS(12.345)), "12.3 mm/s");
        assert_eq!(Celsius(0.0).to_kelvin(), 273.15);
    }

    #[test]
    fn serde_is_transparent() -> Result<(), serde_json::Error> {
        #[derive(Serialize, Deserialize, PartialEq, Debug)]
        struct S {
            v: MmPerS,
        }
        assert_eq!(serde_json::to_string(&S { v: MmPerS(5.0) })?, r#"{"v":5.0}"#);
        assert_eq!(serde_json::from_str::<S>(r#"{"v":2.5}"#)?, S { v: MmPerS(2.5) });
        Ok(())
    }
}
