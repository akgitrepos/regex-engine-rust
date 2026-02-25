use crate::ast::Node;
use crate::automata::nfa::{
    CharSetMatcher, Nfa, State, StateId, StateKind, Transition, TransitionCondition,
};
use crate::error::CompileError;
use crate::syntax::parse_pattern;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PatchSlot {
    EpsilonOut1,
    EpsilonOut2,
    TransitionOut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PatchRef {
    state: StateId,
    slot: PatchSlot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Fragment {
    start: StateId,
    outs: Vec<PatchRef>,
}

#[derive(Default)]
struct Builder {
    states: Vec<State>,
}

impl Builder {
    fn push_state(&mut self, kind: StateKind, is_accept: bool) -> StateId {
        let id = self.states.len();
        self.states.push(State {
            id,
            kind,
            is_accept,
        });
        id
    }

    fn push_epsilon(&mut self, out1: Option<StateId>, out2: Option<StateId>) -> StateId {
        self.push_state(StateKind::Epsilon { out1, out2 }, false)
    }

    fn push_transition(&mut self, condition: TransitionCondition, out: Option<StateId>) -> StateId {
        self.push_state(StateKind::Transition(Transition { condition, out }), false)
    }

    fn push_match(&mut self) -> StateId {
        self.push_state(StateKind::Match, true)
    }

    fn patch(&mut self, refs: &[PatchRef], target: StateId) {
        for patch_ref in refs {
            let state = &mut self.states[patch_ref.state];
            match (&mut state.kind, patch_ref.slot) {
                (StateKind::Epsilon { out1, .. }, PatchSlot::EpsilonOut1) => {
                    *out1 = Some(target);
                }
                (StateKind::Epsilon { out2, .. }, PatchSlot::EpsilonOut2) => {
                    *out2 = Some(target);
                }
                (StateKind::Transition(transition), PatchSlot::TransitionOut) => {
                    transition.out = Some(target);
                }
                _ => unreachable!("invalid patch slot for state kind"),
            }
        }
    }

    fn build_node(&mut self, node: &Node) -> Fragment {
        match node {
            Node::Empty => {
                let start = self.push_epsilon(None, None);
                Fragment {
                    start,
                    outs: vec![PatchRef {
                        state: start,
                        slot: PatchSlot::EpsilonOut1,
                    }],
                }
            }
            Node::Literal(ch) => {
                let start = self.push_transition(TransitionCondition::Literal(*ch), None);
                Fragment {
                    start,
                    outs: vec![PatchRef {
                        state: start,
                        slot: PatchSlot::TransitionOut,
                    }],
                }
            }
            Node::Dot => {
                let start = self.push_transition(TransitionCondition::Dot, None);
                Fragment {
                    start,
                    outs: vec![PatchRef {
                        state: start,
                        slot: PatchSlot::TransitionOut,
                    }],
                }
            }
            Node::Class(char_set) => {
                let start = self.push_transition(
                    TransitionCondition::Class(CharSetMatcher {
                        items: char_set.items.clone(),
                    }),
                    None,
                );
                Fragment {
                    start,
                    outs: vec![PatchRef {
                        state: start,
                        slot: PatchSlot::TransitionOut,
                    }],
                }
            }
            Node::AnchorStart => {
                let start = self.push_transition(TransitionCondition::AssertStart, None);
                Fragment {
                    start,
                    outs: vec![PatchRef {
                        state: start,
                        slot: PatchSlot::TransitionOut,
                    }],
                }
            }
            Node::AnchorEnd => {
                let start = self.push_transition(TransitionCondition::AssertEnd, None);
                Fragment {
                    start,
                    outs: vec![PatchRef {
                        state: start,
                        slot: PatchSlot::TransitionOut,
                    }],
                }
            }
            Node::Group { node, .. } => self.build_node(node),
            Node::Concat(nodes) => {
                let mut iter = nodes.iter();
                let mut acc = self.build_node(iter.next().expect("normalized concat non-empty"));
                for next in iter {
                    let rhs = self.build_node(next);
                    self.patch(&acc.outs, rhs.start);
                    acc = Fragment {
                        start: acc.start,
                        outs: rhs.outs,
                    };
                }
                acc
            }
            Node::Alt(nodes) => {
                let mut iter = nodes.iter();
                let mut acc = self.build_node(iter.next().expect("normalized alt non-empty"));
                for next in iter {
                    let rhs = self.build_node(next);
                    let split = self.push_epsilon(Some(acc.start), Some(rhs.start));

                    let mut outs = acc.outs;
                    outs.extend(rhs.outs);

                    acc = Fragment { start: split, outs };
                }
                acc
            }
            Node::Repeat {
                node,
                min,
                max,
                greedy,
            } => self.build_repeat(node, *min, *max, *greedy),
        }
    }

    fn build_repeat(&mut self, node: &Node, min: u32, max: Option<u32>, greedy: bool) -> Fragment {
        match (min, max) {
            (0, None) => self.build_star(node, greedy),
            (1, None) => self.build_plus(node, greedy),
            (0, Some(1)) => self.build_question(node, greedy),
            _ => unreachable!("parser only emits *, +, ? in v1"),
        }
    }

    fn build_star(&mut self, node: &Node, greedy: bool) -> Fragment {
        let inner = self.build_node(node);
        let (out1, out2, exit_slot) = if greedy {
            (Some(inner.start), None, PatchSlot::EpsilonOut2)
        } else {
            (None, Some(inner.start), PatchSlot::EpsilonOut1)
        };

        let split = self.push_epsilon(out1, out2);
        self.patch(&inner.outs, split);

        Fragment {
            start: split,
            outs: vec![PatchRef {
                state: split,
                slot: exit_slot,
            }],
        }
    }

    fn build_plus(&mut self, node: &Node, greedy: bool) -> Fragment {
        let inner = self.build_node(node);
        let (out1, out2, exit_slot) = if greedy {
            (Some(inner.start), None, PatchSlot::EpsilonOut2)
        } else {
            (None, Some(inner.start), PatchSlot::EpsilonOut1)
        };
        let split = self.push_epsilon(out1, out2);
        self.patch(&inner.outs, split);

        Fragment {
            start: inner.start,
            outs: vec![PatchRef {
                state: split,
                slot: exit_slot,
            }],
        }
    }

    fn build_question(&mut self, node: &Node, greedy: bool) -> Fragment {
        let inner = self.build_node(node);
        let (out1, out2, exit_slot) = if greedy {
            (Some(inner.start), None, PatchSlot::EpsilonOut2)
        } else {
            (None, Some(inner.start), PatchSlot::EpsilonOut1)
        };
        let split = self.push_epsilon(out1, out2);

        let mut outs = inner.outs;
        outs.push(PatchRef {
            state: split,
            slot: exit_slot,
        });

        Fragment { start: split, outs }
    }
}

pub fn compile_ast_to_nfa(ast: &Node) -> Nfa {
    let mut builder = Builder::default();
    let fragment = builder.build_node(ast);
    let accept = builder.push_match();
    builder.patch(&fragment.outs, accept);

    Nfa {
        states: builder.states,
        start: fragment.start,
        accept,
    }
}

pub fn compile_pattern_to_nfa(pattern: &str) -> Result<Nfa, CompileError> {
    let ast = parse_pattern(pattern)?;
    Ok(compile_ast_to_nfa(&ast))
}

#[cfg(test)]
mod tests {
    use crate::automata::nfa::{StateKind, TransitionCondition};

    use super::{compile_ast_to_nfa, compile_pattern_to_nfa};
    use crate::parse_pattern;

    #[test]
    fn compiles_literal_to_single_transition_then_match() {
        let nfa = compile_pattern_to_nfa("a").expect("pattern compiles");
        assert_eq!(nfa.states.len(), 2);
        assert_eq!(nfa.start, 0);
        assert_eq!(nfa.accept, 1);

        match &nfa.states[0].kind {
            StateKind::Transition(transition) => {
                assert_eq!(transition.condition, TransitionCondition::Literal('a'));
                assert_eq!(transition.out, Some(1));
            }
            other => panic!("unexpected start state: {other:?}"),
        }
        assert!(matches!(nfa.states[1].kind, StateKind::Match));
        assert!(nfa.states[1].is_accept);
    }

    #[test]
    fn compiles_alternation_with_split_epsilon() {
        let nfa = compile_pattern_to_nfa("a|b").expect("pattern compiles");
        let start_state = &nfa.states[nfa.start];
        let (left, right) = match start_state.kind {
            StateKind::Epsilon {
                out1: Some(l),
                out2: Some(r),
            } => (l, r),
            ref other => panic!("expected split epsilon, got {other:?}"),
        };

        assert_ne!(left, right);
        assert!(matches!(nfa.states[left].kind, StateKind::Transition(_)));
        assert!(matches!(nfa.states[right].kind, StateKind::Transition(_)));
    }

    #[test]
    fn compiles_anchors_as_assertion_transitions() {
        let nfa = compile_pattern_to_nfa("^ab$").expect("pattern compiles");
        let mut saw_start = false;
        let mut saw_end = false;

        for state in &nfa.states {
            if let StateKind::Transition(transition) = &state.kind {
                if transition.condition == TransitionCondition::AssertStart {
                    saw_start = true;
                }
                if transition.condition == TransitionCondition::AssertEnd {
                    saw_end = true;
                }
            }
        }

        assert!(saw_start);
        assert!(saw_end);
    }

    #[test]
    fn all_non_match_states_are_fully_patched() {
        let ast = parse_pattern("(ab|c)*d?").expect("pattern parses");
        let nfa = compile_ast_to_nfa(&ast);

        for state in &nfa.states {
            match &state.kind {
                StateKind::Epsilon { out1, out2 } => {
                    assert!(out1.is_some() || out2.is_some());
                }
                StateKind::Transition(transition) => {
                    assert!(transition.out.is_some());
                }
                StateKind::Match => {}
            }
        }
    }
}
