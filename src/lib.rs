#![forbid(unsafe_code)]

//! Regex engine implementation targeting the mini-challenge semantics contract.

pub mod ast;
pub mod error;
pub mod syntax;

pub use error::{CompileError, CompileErrorKind, Span};
pub use syntax::parse_pattern;
