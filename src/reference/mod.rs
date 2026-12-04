//! Profile-aware Kumir 2.1 language implementation and host contracts.
//!
//! The reference API targets the versioned 2.1.0-rc11 classic and high-grade
//! manuals. Graphics, files, keyboard input, and executor environments remain
//! host services; the interpreter never accesses those resources directly.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub const MAX_INTEGER: i32 = i32::MAX;
pub const MIN_INTEGER: i32 = i32::MIN;
pub const MAX_STEPS: usize = 1_000_000;
pub const MAX_TABLE_ELEMENTS: usize = 1_000_000;

include!("model.rs");
include!("syntax/parser.rs");
include!("syntax/expressions.rs");
include!("modules.rs");
include!("analysis.rs");
include!("runtime.rs");
include!("builtins.rs");
