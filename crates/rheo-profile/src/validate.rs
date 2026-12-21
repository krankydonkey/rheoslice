// SPDX-License-Identifier: AGPL-3.0-or-later
//! Small helper for collecting validation issues.

use crate::Issue;

#[derive(Debug, Default)]
pub(crate) struct Checker {
    pub(crate) issues: Vec<Issue>,
}

impl Checker {
    pub(crate) fn fail(&mut self, path: &str, message: impl Into<String>) {
        self.issues.push(Issue {
            path: path.to_owned(),
            message: message.into(),
        });
    }

    pub(crate) fn positive(&mut self, path: &str, value: f64) {
        if !(value.is_finite() && value > 0.0) {
            self.fail(path, format!("must be a positive number (got {value})"));
        }
    }

    pub(crate) fn non_negative(&mut self, path: &str, value: f64) {
        if !(value.is_finite() && value >= 0.0) {
            self.fail(path, format!("must be zero or positive (got {value})"));
        }
    }

    pub(crate) fn range(&mut self, path: &str, value: f64, min: f64, max: f64) {
        if !(value.is_finite() && (min..=max).contains(&value)) {
            self.fail(path, format!("must be between {min} and {max} (got {value})"));
        }
    }

    pub(crate) fn finish(self) -> Vec<Issue> {
        self.issues
    }
}
