use crate::ast::{CharSet, ClassItem, Node};
use crate::error::{CompileError, CompileErrorKind};

use super::lexer::{Token, TokenKind, lex};

pub fn parse_pattern(pattern: &str) -> Result<Node, CompileError> {
    let tokens = lex(pattern)?;
    let mut parser = Parser::new(tokens);
    let ast = parser.parse_regex()?;

    if !parser.at_end() {
        let token = parser.current();
        return Err(CompileError::new(
            CompileErrorKind::TrailingTokens,
            token.span,
            "trailing tokens after valid expression",
        ));
    }

    Ok(ast.normalize())
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    next_group_id: usize,
}

impl Parser {
    fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            pos: 0,
            next_group_id: 1,
        }
    }

    fn parse_regex(&mut self) -> Result<Node, CompileError> {
        self.parse_alternation(false)
    }

    fn parse_alternation(&mut self, in_group: bool) -> Result<Node, CompileError> {
        let mut branches = Vec::new();
        let first = self.parse_concatenation(in_group)?;

        if matches!(first, Node::Empty) && self.check(&TokenKind::Pipe) {
            let pipe = self.current();
            return Err(CompileError::new(
                CompileErrorKind::EmptyAlternation,
                pipe.span,
                "empty alternation branch",
            ));
        }

        branches.push(first);

        while self.matches(&TokenKind::Pipe) {
            let pipe = self.previous().clone();
            if self.concatenation_ends_here(in_group) {
                return Err(CompileError::new(
                    CompileErrorKind::EmptyAlternation,
                    pipe.span,
                    "empty alternation branch",
                ));
            }
            branches.push(self.parse_concatenation(in_group)?);
        }

        if branches.len() == 1 {
            Ok(branches.pop().expect("len checked"))
        } else {
            Ok(Node::Alt(branches))
        }
    }

    fn parse_concatenation(&mut self, in_group: bool) -> Result<Node, CompileError> {
        let mut parts = Vec::new();
        while self.can_start_atom(in_group) {
            parts.push(self.parse_quantified_atom(in_group)?);
        }

        match parts.len() {
            0 => {
                if self.previous_is_pipe() {
                    return Err(CompileError::new(
                        CompileErrorKind::EmptyAlternation,
                        self.previous().span,
                        "empty alternation branch",
                    ));
                }
                Ok(Node::Empty)
            }
            1 => Ok(parts.pop().expect("len checked")),
            _ => Ok(Node::Concat(parts)),
        }
    }

    fn parse_quantified_atom(&mut self, in_group: bool) -> Result<Node, CompileError> {
        let mut node = self.parse_atom(in_group)?;
        loop {
            let next = self.current();
            let (min, max) = match next.kind {
                TokenKind::Star => (0, None),
                TokenKind::Plus => (1, None),
                TokenKind::Question => (0, Some(1)),
                _ => break,
            };
            self.advance();
            node = Node::Repeat {
                node: Box::new(node),
                min,
                max,
                greedy: true,
            };
        }
        Ok(node)
    }

    fn parse_atom(&mut self, in_group: bool) -> Result<Node, CompileError> {
        let token = self.current().clone();
        match &token.kind {
            TokenKind::Literal(ch) => {
                self.advance();
                Ok(Node::Literal(*ch))
            }
            TokenKind::Dot => {
                self.advance();
                Ok(Node::Dot)
            }
            TokenKind::Dash => {
                self.advance();
                Ok(Node::Literal('-'))
            }
            TokenKind::Caret => {
                self.advance();
                Ok(Node::AnchorStart)
            }
            TokenKind::Dollar => {
                self.advance();
                Ok(Node::AnchorEnd)
            }
            TokenKind::PredefinedClass(class) => {
                self.advance();
                Ok(Node::Class(CharSet {
                    items: vec![ClassItem::Predefined(class.clone())],
                }))
            }
            TokenKind::LParen => self.parse_group(),
            TokenKind::LBracket => self.parse_class(),
            TokenKind::RParen if in_group => Err(CompileError::new(
                CompileErrorKind::UnexpectedToken,
                token.span,
                "unexpected ')'",
            )),
            TokenKind::RParen => Err(CompileError::new(
                CompileErrorKind::UnmatchedParen,
                token.span,
                "unmatched ')'",
            )),
            TokenKind::Star | TokenKind::Plus | TokenKind::Question => Err(CompileError::new(
                CompileErrorKind::QuantifierWithoutAtom,
                token.span,
                "quantifier without target atom",
            )),
            TokenKind::Pipe | TokenKind::End => Err(CompileError::new(
                CompileErrorKind::UnexpectedToken,
                token.span,
                "expected atom",
            )),
            TokenKind::RBracket => Err(CompileError::new(
                CompileErrorKind::UnexpectedToken,
                token.span,
                "unexpected ']'",
            )),
        }
    }

    fn parse_group(&mut self) -> Result<Node, CompileError> {
        self.consume(TokenKind::LParen)?;
        let group_id = self.next_group_id;
        self.next_group_id += 1;

        let expr = self.parse_alternation(true)?;
        if self.matches(&TokenKind::RParen) {
            Ok(Node::Group {
                id: group_id,
                node: Box::new(expr),
            })
        } else {
            Err(CompileError::new(
                CompileErrorKind::UnmatchedParen,
                self.current().span,
                "unclosed '('",
            ))
        }
    }

    fn parse_class(&mut self) -> Result<Node, CompileError> {
        self.consume(TokenKind::LBracket)?;
        let mut items = Vec::new();
        let mut saw_any = false;

        while !self.check(&TokenKind::RBracket) {
            if self.at_end() {
                return Err(CompileError::new(
                    CompileErrorKind::UnmatchedClass,
                    self.current().span,
                    "unclosed character class",
                ));
            }

            let atom = self.parse_class_atom()?;
            saw_any = true;

            if let Some(start_ch) = atom.as_range_candidate()
                && self.check(&TokenKind::Dash)
            {
                let dash_span = self.current().span;
                self.advance();

                if self.check(&TokenKind::RBracket) {
                    items.push(atom);
                    items.push(ClassItem::Char('-'));
                    continue;
                }

                let rhs = self.parse_class_atom()?;
                if let Some(end_ch) = rhs.as_range_candidate() {
                    if start_ch > end_ch {
                        return Err(CompileError::new(
                            CompileErrorKind::InvalidRange,
                            dash_span,
                            format!("invalid class range: {start_ch}-{end_ch}"),
                        ));
                    }
                    items.push(ClassItem::Range(start_ch, end_ch));
                    continue;
                }

                items.push(atom);
                items.push(ClassItem::Char('-'));
                items.push(rhs);
                continue;
            }

            items.push(atom);
        }

        if !saw_any {
            return Err(CompileError::new(
                CompileErrorKind::UnexpectedToken,
                self.current().span,
                "empty character class",
            ));
        }

        self.consume(TokenKind::RBracket)?;
        Ok(Node::Class(CharSet { items }))
    }

    fn parse_class_atom(&mut self) -> Result<ClassItem, CompileError> {
        let token = self.current().clone();
        match token.kind {
            TokenKind::Literal(ch) => {
                self.advance();
                Ok(ClassItem::Char(ch))
            }
            TokenKind::Dash => {
                self.advance();
                Ok(ClassItem::Char('-'))
            }
            TokenKind::Dot => {
                self.advance();
                Ok(ClassItem::Char('.'))
            }
            TokenKind::Caret => {
                self.advance();
                Ok(ClassItem::Char('^'))
            }
            TokenKind::Dollar => {
                self.advance();
                Ok(ClassItem::Char('$'))
            }
            TokenKind::Pipe => {
                self.advance();
                Ok(ClassItem::Char('|'))
            }
            TokenKind::Plus => {
                self.advance();
                Ok(ClassItem::Char('+'))
            }
            TokenKind::Star => {
                self.advance();
                Ok(ClassItem::Char('*'))
            }
            TokenKind::Question => {
                self.advance();
                Ok(ClassItem::Char('?'))
            }
            TokenKind::LParen => {
                self.advance();
                Ok(ClassItem::Char('('))
            }
            TokenKind::RParen => {
                self.advance();
                Ok(ClassItem::Char(')'))
            }
            TokenKind::LBracket => {
                self.advance();
                Ok(ClassItem::Char('['))
            }
            TokenKind::RBracket | TokenKind::End => Err(CompileError::new(
                CompileErrorKind::UnexpectedToken,
                token.span,
                "expected class element",
            )),
            TokenKind::PredefinedClass(class) => {
                self.advance();
                Ok(ClassItem::Predefined(class))
            }
        }
    }

    fn can_start_atom(&self, in_group: bool) -> bool {
        let token = self.current();
        match token.kind {
            TokenKind::End | TokenKind::Pipe | TokenKind::RBracket => false,
            TokenKind::RParen if in_group => false,
            _ => true,
        }
    }

    fn concatenation_ends_here(&self, in_group: bool) -> bool {
        let token = self.current();
        match token.kind {
            TokenKind::End | TokenKind::Pipe | TokenKind::RBracket => true,
            TokenKind::RParen if in_group => true,
            _ => false,
        }
    }

    fn at_end(&self) -> bool {
        matches!(self.current().kind, TokenKind::End)
    }

    fn current(&self) -> &Token {
        &self.tokens[self.pos]
    }

    fn previous(&self) -> &Token {
        if self.pos == 0 {
            &self.tokens[0]
        } else {
            &self.tokens[self.pos - 1]
        }
    }

    fn previous_is_pipe(&self) -> bool {
        self.pos > 0 && matches!(self.previous().kind, TokenKind::Pipe)
    }

    fn check(&self, kind: &TokenKind) -> bool {
        token_kind_eq(&self.current().kind, kind)
    }

    fn matches(&mut self, kind: &TokenKind) -> bool {
        if self.check(kind) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn advance(&mut self) {
        if !self.at_end() {
            self.pos += 1;
        }
    }

    fn consume(&mut self, expected: TokenKind) -> Result<(), CompileError> {
        if token_kind_eq(&self.current().kind, &expected) {
            self.advance();
            return Ok(());
        }

        let token = self.current();
        Err(CompileError::new(
            CompileErrorKind::UnexpectedToken,
            token.span,
            format!("expected {:?}", expected),
        ))
    }
}

fn token_kind_eq(left: &TokenKind, right: &TokenKind) -> bool {
    use TokenKind::*;

    matches!(
        (left, right),
        (Dot, Dot)
            | (Pipe, Pipe)
            | (Star, Star)
            | (Plus, Plus)
            | (Question, Question)
            | (LParen, LParen)
            | (RParen, RParen)
            | (LBracket, LBracket)
            | (RBracket, RBracket)
            | (Caret, Caret)
            | (Dollar, Dollar)
            | (Dash, Dash)
            | (End, End)
    )
}

trait ClassItemExt {
    fn as_range_candidate(&self) -> Option<char>;
}

impl ClassItemExt for ClassItem {
    fn as_range_candidate(&self) -> Option<char> {
        match self {
            ClassItem::Char(ch) => Some(*ch),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::ast::{ClassItem, Node, PredefinedClass};
    use crate::error::CompileErrorKind;

    use super::parse_pattern;

    #[test]
    fn parses_precedence_concat_over_alt() {
        let ast = parse_pattern("ab|cd").expect("valid pattern");
        assert_eq!(
            ast,
            Node::Alt(vec![
                Node::Concat(vec![Node::Literal('a'), Node::Literal('b')]),
                Node::Concat(vec![Node::Literal('c'), Node::Literal('d')])
            ])
        );
    }

    #[test]
    fn parses_quantifiers() {
        let ast = parse_pattern("a*bc+").expect("valid pattern");
        assert_eq!(
            ast,
            Node::Concat(vec![
                Node::Repeat {
                    node: Box::new(Node::Literal('a')),
                    min: 0,
                    max: None,
                    greedy: true,
                },
                Node::Literal('b'),
                Node::Repeat {
                    node: Box::new(Node::Literal('c')),
                    min: 1,
                    max: None,
                    greedy: true,
                }
            ])
        );
    }

    #[test]
    fn parses_group_ids_in_open_order() {
        let ast = parse_pattern("(a)(b)").expect("valid pattern");
        assert_eq!(
            ast,
            Node::Concat(vec![
                Node::Group {
                    id: 1,
                    node: Box::new(Node::Literal('a')),
                },
                Node::Group {
                    id: 2,
                    node: Box::new(Node::Literal('b')),
                },
            ])
        );
    }

    #[test]
    fn parses_character_class_with_range_and_predefined() {
        let ast = parse_pattern("[a-z\\d]").expect("valid class");
        assert_eq!(
            ast,
            Node::Class(crate::ast::CharSet {
                items: vec![
                    ClassItem::Range('a', 'z'),
                    ClassItem::Predefined(PredefinedClass::Digit)
                ]
            })
        );
    }

    #[test]
    fn rejects_invalid_escape() {
        let err = parse_pattern("\\q").expect_err("must fail");
        assert_eq!(err.kind, CompileErrorKind::InvalidEscape);
    }

    #[test]
    fn rejects_unmatched_paren() {
        let err = parse_pattern("(ab").expect_err("must fail");
        assert_eq!(err.kind, CompileErrorKind::UnmatchedParen);
    }

    #[test]
    fn rejects_invalid_range() {
        let err = parse_pattern("[z-a]").expect_err("must fail");
        assert_eq!(err.kind, CompileErrorKind::InvalidRange);
    }

    #[test]
    fn rejects_empty_alternation() {
        let err = parse_pattern("a|").expect_err("must fail");
        assert_eq!(err.kind, CompileErrorKind::EmptyAlternation);

        let err = parse_pattern("|a").expect_err("must fail");
        assert_eq!(err.kind, CompileErrorKind::EmptyAlternation);
    }

    #[test]
    fn rejects_leading_quantifier() {
        let err = parse_pattern("*a").expect_err("must fail");
        assert_eq!(err.kind, CompileErrorKind::QuantifierWithoutAtom);
    }
}
