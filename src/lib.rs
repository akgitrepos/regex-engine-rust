#![forbid(unsafe_code)]

//! Regex engine implementation targeting the mini-challenge semantics contract.

pub mod ast;
pub mod automata;
pub mod engine;
pub mod error;
pub mod syntax;

pub use automata::{
    compile_ast_to_nfa, compile_pattern_to_nfa, CacheMetrics, Nfa, State, StateId, StateKind,
    Transition,
};
pub use engine::{compile, FindAll, Match, Regex};
pub use error::{CompileError, CompileErrorKind, Span};
pub use syntax::parse_pattern;
