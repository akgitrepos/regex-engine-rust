use crate::automata::{compile_pattern_to_nfa, longest_match_from, Nfa};
use crate::error::CompileError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Match {
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone)]
pub struct Regex {
    nfa: Nfa,
}

pub fn compile(pattern: &str) -> Result<Regex, CompileError> {
    let nfa = compile_pattern_to_nfa(pattern)?;
    Ok(Regex { nfa })
}

impl Regex {
    pub fn is_match(&self, text: &str) -> bool {
        self.find_first(text).is_some()
    }

    pub fn find_first(&self, text: &str) -> Option<Match> {
        for start in start_positions(text) {
            if let Some(end) = longest_match_from(&self.nfa, text, start) {
                return Some(Match { start, end });
            }
        }
        None
    }
}

fn start_positions(text: &str) -> impl Iterator<Item = usize> + '_ {
    text.char_indices()
        .map(|(idx, _)| idx)
        .chain(core::iter::once(text.len()))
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
}
