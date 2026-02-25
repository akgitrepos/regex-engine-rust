#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PredefinedClass {
    Digit,
    Word,
    Space,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClassItem {
    Char(char),
    Range(char, char),
    Predefined(PredefinedClass),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CharSet {
    pub items: Vec<ClassItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
    Empty,
    Literal(char),
    Dot,
    Concat(Vec<Node>),
    Alt(Vec<Node>),
    Repeat {
        node: Box<Node>,
        min: u32,
        max: Option<u32>,
        greedy: bool,
    },
    Class(CharSet),
    AnchorStart,
    AnchorEnd,
    Group {
        id: usize,
        node: Box<Node>,
    },
}

impl Node {
    pub fn normalize(self) -> Self {
        match self {
            Node::Concat(children) => {
                let mut out = Vec::new();
                for child in children.into_iter().map(Self::normalize) {
                    match child {
                        Node::Empty => {}
                        Node::Concat(grand_children) => out.extend(grand_children),
                        other => out.push(other),
                    }
                }
                match out.len() {
                    0 => Node::Empty,
                    1 => out.pop().expect("len checked"),
                    _ => Node::Concat(out),
                }
            }
            Node::Alt(children) => {
                let mut out = Vec::new();
                for child in children.into_iter().map(Self::normalize) {
                    match child {
                        Node::Alt(grand_children) => out.extend(grand_children),
                        other => out.push(other),
                    }
                }
                match out.len() {
                    0 => Node::Empty,
                    1 => out.pop().expect("len checked"),
                    _ => Node::Alt(out),
                }
            }
            Node::Repeat {
                node,
                min,
                max,
                greedy,
            } => {
                let normalized = node.normalize();
                if normalized == Node::Empty {
                    Node::Empty
                } else {
                    Node::Repeat {
                        node: Box::new(normalized),
                        min,
                        max,
                        greedy,
                    }
                }
            }
            Node::Group { id, node } => Node::Group {
                id,
                node: Box::new(node.normalize()),
            },
            other => other,
        }
    }
}
