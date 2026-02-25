mod compiler;
mod dfa_cache;
mod nfa;
mod simulate;

pub use compiler::{compile_ast_to_nfa, compile_pattern_to_nfa};
pub use dfa_cache::{CacheKey, CacheMetrics, DfaCache};
pub use nfa::{CharSetMatcher, Nfa, State, StateId, StateKind, Transition, TransitionCondition};
pub use simulate::{longest_match_from, longest_match_from_with_cache};
