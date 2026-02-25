mod compiler;
mod nfa;
mod simulate;

pub use compiler::{compile_ast_to_nfa, compile_pattern_to_nfa};
pub use nfa::{
    CharSetMatcher, Nfa, State, StateId, StateKind, Transition, TransitionCondition,
};
pub use simulate::longest_match_from;
