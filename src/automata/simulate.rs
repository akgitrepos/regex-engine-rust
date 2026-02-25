use crate::ast::{ClassItem, PredefinedClass};

use super::{CacheKey, DfaCache, Nfa, StateId, StateKind, TransitionCondition};

pub fn longest_match_from(nfa: &Nfa, text: &str, start: usize) -> Option<usize> {
    longest_match_from_with_cache(nfa, text, start, None)
}

pub fn longest_match_from_with_cache(
    nfa: &Nfa,
    text: &str,
    start: usize,
    mut cache: Option<&mut DfaCache>,
) -> Option<usize> {
    if start > text.len() || !text.is_char_boundary(start) {
        return None;
    }

    let text_len = text.len();
    let mut current = epsilon_closure(nfa, &[nfa.start], start, text_len);
    let mut best_end = contains_accept(nfa, &current).then_some(start);

    let mut iter = text[start..].char_indices();
    while let Some((offset, ch)) = iter.next() {
        let pos = start + offset;
        let next_pos = pos + ch.len_utf8();

        if let Some(cache_impl) = cache.as_deref_mut() {
            let key = CacheKey {
                states: current.clone(),
                ch,
            };
            if let Some(cached_next) = cache_impl.get(&key) {
                current = cached_next;
            } else {
                let mut next_seeds = Vec::new();
                for &state_id in &current {
                    let state = &nfa.states[state_id];
                    if let StateKind::Transition(transition) = &state.kind {
                        if is_consuming_match(&transition.condition, ch) {
                            if let Some(out) = transition.out {
                                next_seeds.push(out);
                            }
                        }
                    }
                }

                if next_seeds.is_empty() {
                    break;
                }

                current = epsilon_closure(nfa, &next_seeds, next_pos, text_len);
                cache_impl.insert(key, current.clone());
            }
        } else {
            let mut next_seeds = Vec::new();
            for &state_id in &current {
                let state = &nfa.states[state_id];
                if let StateKind::Transition(transition) = &state.kind {
                    if is_consuming_match(&transition.condition, ch) {
                        if let Some(out) = transition.out {
                            next_seeds.push(out);
                        }
                    }
                }
            }

            if next_seeds.is_empty() {
                break;
            }

            current = epsilon_closure(nfa, &next_seeds, next_pos, text_len);
        }

        if contains_accept(nfa, &current) {
            best_end = Some(next_pos);
        }
    }

    best_end
}

fn epsilon_closure(nfa: &Nfa, seeds: &[StateId], pos: usize, text_len: usize) -> Vec<StateId> {
    let mut stack = seeds.to_vec();
    let mut seen = vec![false; nfa.states.len()];
    let mut out = Vec::new();

    while let Some(state_id) = stack.pop() {
        if seen[state_id] {
            continue;
        }
        seen[state_id] = true;
        out.push(state_id);

        let state = &nfa.states[state_id];
        match &state.kind {
            StateKind::Epsilon { out1, out2 } => {
                if let Some(next) = out1 {
                    stack.push(*next);
                }
                if let Some(next) = out2 {
                    stack.push(*next);
                }
            }
            StateKind::Transition(transition) => {
                if let Some(next) = transition.out {
                    match transition.condition {
                        TransitionCondition::AssertStart if pos == 0 => stack.push(next),
                        TransitionCondition::AssertEnd if pos == text_len => stack.push(next),
                        _ => {}
                    }
                }
            }
            StateKind::Match => {}
        }
    }

    out.sort_unstable();
    out
}

fn contains_accept(nfa: &Nfa, states: &[StateId]) -> bool {
    states.iter().any(|&id| nfa.states[id].is_accept)
}

fn is_consuming_match(condition: &TransitionCondition, ch: char) -> bool {
    match condition {
        TransitionCondition::Literal(expected) => *expected == ch,
        TransitionCondition::Dot => ch != '\n',
        TransitionCondition::Class(class) => {
            class.items.iter().any(|item| class_item_matches(item, ch))
        }
        TransitionCondition::AssertStart | TransitionCondition::AssertEnd => false,
    }
}

fn class_item_matches(item: &ClassItem, ch: char) -> bool {
    match item {
        ClassItem::Char(expected) => *expected == ch,
        ClassItem::Range(start, end) => *start <= ch && ch <= *end,
        ClassItem::Predefined(class) => match class {
            PredefinedClass::Digit => ch.is_ascii_digit(),
            PredefinedClass::Word => ch.is_ascii_alphanumeric() || ch == '_',
            PredefinedClass::Space => ch.is_ascii_whitespace(),
        },
    }
}

#[cfg(test)]
mod tests {
    use crate::automata::DfaCache;
    use crate::compile_pattern_to_nfa;

    use super::{longest_match_from, longest_match_from_with_cache};

    #[test]
    fn finds_longest_match_from_given_start() {
        let nfa = compile_pattern_to_nfa("ab*").expect("compiles");
        let m = longest_match_from(&nfa, "abbbx", 0);
        assert_eq!(m, Some(4));
    }

    #[test]
    fn respects_start_anchor() {
        let nfa = compile_pattern_to_nfa("^a").expect("compiles");
        assert_eq!(longest_match_from(&nfa, "ba", 1), None);
        assert_eq!(longest_match_from(&nfa, "a", 0), Some(1));
    }

    #[test]
    fn respects_end_anchor() {
        let nfa = compile_pattern_to_nfa("a$").expect("compiles");
        assert_eq!(longest_match_from(&nfa, "a", 0), Some(1));
        assert_eq!(longest_match_from(&nfa, "ab", 0), None);
    }

    #[test]
    fn dot_excludes_newline() {
        let nfa = compile_pattern_to_nfa(".").expect("compiles");
        assert_eq!(longest_match_from(&nfa, "x", 0), Some(1));
        assert_eq!(longest_match_from(&nfa, "\n", 0), None);
    }

    #[test]
    fn dfa_cache_records_hits_on_repeated_runs() {
        let nfa = compile_pattern_to_nfa("ab+").expect("compiles");
        let mut cache = DfaCache::new(128);

        let first = longest_match_from_with_cache(&nfa, "abbbx", 0, Some(&mut cache));
        let second = longest_match_from_with_cache(&nfa, "abbbx", 0, Some(&mut cache));

        assert_eq!(first, Some(4));
        assert_eq!(second, Some(4));
        let metrics = cache.metrics();
        assert!(metrics.hits > 0);
        assert!(metrics.inserts > 0);
    }
}
