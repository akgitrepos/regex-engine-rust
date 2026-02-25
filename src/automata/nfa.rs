use crate::ast::ClassItem;

pub type StateId = usize;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nfa {
    pub states: Vec<State>,
    pub start: StateId,
    pub accept: StateId,
}

impl Nfa {
    pub fn state(&self, id: StateId) -> &State {
        &self.states[id]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct State {
    pub id: StateId,
    pub kind: StateKind,
    pub is_accept: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StateKind {
    Epsilon {
        out1: Option<StateId>,
        out2: Option<StateId>,
    },
    Transition(Transition),
    Match,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transition {
    pub condition: TransitionCondition,
    pub out: Option<StateId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransitionCondition {
    Literal(char),
    Dot,
    Class(CharSetMatcher),
    AssertStart,
    AssertEnd,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CharSetMatcher {
    pub items: Vec<ClassItem>,
}
