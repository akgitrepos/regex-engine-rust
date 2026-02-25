use std::cell::RefCell;

use crate::automata::{
    compile_pattern_to_nfa, longest_match_from, longest_match_from_with_cache, CacheMetrics,
    DfaCache, Nfa, StateKind, TransitionCondition,
};
use crate::error::CompileError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Match {
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone)]
pub struct Regex {
    nfa: Nfa,
    has_assertions: bool,
    dfa_cache: RefCell<DfaCache>,
}

#[derive(Debug)]
pub struct FindAll<'r, 't> {
    regex: &'r Regex,
    text: &'t str,
    cursor: usize,
    done: bool,
}

pub fn compile(pattern: &str) -> Result<Regex, CompileError> {
    let nfa = compile_pattern_to_nfa(pattern)?;
    let has_assertions = nfa.states.iter().any(|state| match &state.kind {
        StateKind::Transition(transition) => {
            matches!(
                transition.condition,
                TransitionCondition::AssertStart | TransitionCondition::AssertEnd
            )
        }
        _ => false,
    });

    Ok(Regex {
        nfa,
        has_assertions,
        dfa_cache: RefCell::new(DfaCache::new(4096)),
    })
}

impl Regex {
    pub fn is_match(&self, text: &str) -> bool {
        self.find_first(text).is_some()
    }

    pub fn find_first(&self, text: &str) -> Option<Match> {
        for start in start_positions(text) {
            let maybe_end = if self.has_assertions {
                longest_match_from(&self.nfa, text, start)
            } else {
                let mut cache = self.dfa_cache.borrow_mut();
                longest_match_from_with_cache(&self.nfa, text, start, Some(&mut cache))
            };

            if let Some(end) = maybe_end {
                return Some(Match { start, end });
            }
        }
        None
    }

    pub fn find_all<'r, 't>(&'r self, text: &'t str) -> FindAll<'r, 't> {
        FindAll {
            regex: self,
            text,
            cursor: 0,
            done: false,
        }
    }
}

impl<'r, 't> Iterator for FindAll<'r, 't> {
    type Item = Match;

    fn next(&mut self) -> Option<Self::Item> {
        if self.done {
            return None;
        }

        while self.cursor <= self.text.len() {
            let start = self.cursor;
            let maybe_end = if self.regex.has_assertions {
                longest_match_from(&self.regex.nfa, self.text, start)
            } else {
                let mut cache = self.regex.dfa_cache.borrow_mut();
                longest_match_from_with_cache(&self.regex.nfa, self.text, start, Some(&mut cache))
            };

            if let Some(end) = maybe_end {
                let m = Match { start, end };
                if end > start {
                    self.cursor = end;
                } else if start == self.text.len() {
                    self.done = true;
                } else {
                    self.cursor = advance_one_code_unit(self.text, start);
                }
                return Some(m);
            }

            if start == self.text.len() {
                self.done = true;
                break;
            }
            self.cursor = advance_one_code_unit(self.text, start);
        }

        self.done = true;
        None
    }
}

impl Regex {
    pub fn cache_metrics(&self) -> CacheMetrics {
        self.dfa_cache.borrow().metrics()
    }

    pub fn clear_cache(&self) {
        self.dfa_cache.borrow_mut().clear();
    }
}

fn start_positions(text: &str) -> impl Iterator<Item = usize> + '_ {
    text.char_indices()
        .map(|(idx, _)| idx)
        .chain(core::iter::once(text.len()))
}

fn advance_one_code_unit(text: &str, at: usize) -> usize {
    let mut next = at.saturating_add(1);
    while next < text.len() && !text.is_char_boundary(next) {
        next += 1;
    }
    next.min(text.len())
}

#[cfg(test)]
mod tests {
    use super::{compile, Match};

    #[test]
    fn is_match_checks_any_position() {
        let regex = compile("ab").expect("compile success");
        assert!(regex.is_match("xxabyy"));
        assert!(!regex.is_match("axby"));
    }

    #[test]
    fn find_first_prefers_earliest_start() {
        let regex = compile("ab|b").expect("compile success");
        assert_eq!(regex.find_first("zzabbb"), Some(Match { start: 2, end: 4 }));
    }

    #[test]
    fn find_first_prefers_longest_on_same_start() {
        let regex = compile("a|ab").expect("compile success");
        assert_eq!(regex.find_first("ab"), Some(Match { start: 0, end: 2 }));
    }

    #[test]
    fn anchors_work_with_search_api() {
        let regex = compile("^ab$").expect("compile success");
        assert_eq!(regex.find_first("ab"), Some(Match { start: 0, end: 2 }));
        assert_eq!(regex.find_first("zab"), None);
    }

    #[test]
    fn class_shortcuts_follow_ascii_semantics() {
        let regex = compile("\\d+").expect("compile success");
        assert_eq!(regex.find_first("x123y"), Some(Match { start: 1, end: 4 }));
        assert_eq!(regex.find_first("x٣y"), None);
    }

    #[test]
    fn find_all_returns_non_overlapping_matches() {
        let regex = compile("aba|ab").expect("compile success");
        let matches: Vec<Match> = regex.find_all("ababa").collect();
        assert_eq!(matches, vec![Match { start: 0, end: 3 }]);
    }

    #[test]
    fn find_all_advances_on_zero_length_matches() {
        let regex = compile("a*").expect("compile success");
        let matches: Vec<Match> = regex.find_all("bbb").collect();
        assert_eq!(
            matches,
            vec![
                Match { start: 0, end: 0 },
                Match { start: 1, end: 1 },
                Match { start: 2, end: 2 },
                Match { start: 3, end: 3 },
            ]
        );
    }

    #[test]
    fn find_all_handles_multibyte_text_without_looping() {
        let regex = compile("a*").expect("compile success");
        let matches: Vec<Match> = regex.find_all("é").collect();
        assert_eq!(
            matches,
            vec![Match { start: 0, end: 0 }, Match { start: 2, end: 2 }]
        );
    }

    #[test]
    fn cache_metrics_increase_on_repeated_queries() {
        let regex = compile("ab+").expect("compile success");
        regex.clear_cache();

        assert!(regex.is_match("abbbbbx"));
        let after_first = regex.cache_metrics();
        assert!(after_first.inserts > 0);

        assert!(regex.is_match("abbbbbx"));
        let after_second = regex.cache_metrics();
        assert!(after_second.hits > after_first.hits);
    }
}
