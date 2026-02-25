use crate::ast::PredefinedClass;
use crate::error::{CompileError, CompileErrorKind, Span};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenKind {
    Literal(char),
    Dot,
    Pipe,
    Star,
    Plus,
    Question,
    LParen,
    RParen,
    LBracket,
    RBracket,
    Caret,
    Dollar,
    Dash,
    PredefinedClass(PredefinedClass),
    End,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

pub fn lex(pattern: &str) -> Result<Vec<Token>, CompileError> {
    let mut tokens = Vec::new();
    let mut iter = pattern.char_indices().peekable();

    while let Some((start, ch)) = iter.next() {
        let end = start + ch.len_utf8();
        let span = Span::new(start, end);
        let kind = match ch {
            '.' => TokenKind::Dot,
            '|' => TokenKind::Pipe,
            '*' => TokenKind::Star,
            '+' => TokenKind::Plus,
            '?' => TokenKind::Question,
            '(' => TokenKind::LParen,
            ')' => TokenKind::RParen,
            '[' => TokenKind::LBracket,
            ']' => TokenKind::RBracket,
            '^' => TokenKind::Caret,
            '$' => TokenKind::Dollar,
            '-' => TokenKind::Dash,
            '\\' => {
                let Some((esc_start, esc)) = iter.next() else {
                    return Err(CompileError::new(
                        CompileErrorKind::UnexpectedEnd,
                        Span::new(start, end),
                        "dangling escape",
                    ));
                };
                let esc_end = esc_start + esc.len_utf8();
                let esc_span = Span::new(start, esc_end);
                match esc {
                    'd' => TokenKind::PredefinedClass(PredefinedClass::Digit),
                    'w' => TokenKind::PredefinedClass(PredefinedClass::Word),
                    's' => TokenKind::PredefinedClass(PredefinedClass::Space),
                    't' => TokenKind::Literal('\t'),
                    'n' => TokenKind::Literal('\n'),
                    '\\' | '.' | '[' | ']' | '(' | ')' | '|' | '*' | '+' | '?' | '^' | '$'
                    | '-' => TokenKind::Literal(esc),
                    _ => {
                        return Err(CompileError::new(
                            CompileErrorKind::InvalidEscape,
                            esc_span,
                            format!("invalid escape sequence: \\{esc}"),
                        ));
                    }
                }
            }
            other => TokenKind::Literal(other),
        };

        tokens.push(Token { kind, span });
    }

    tokens.push(Token {
        kind: TokenKind::End,
        span: Span::new(pattern.len(), pattern.len()),
    });

    Ok(tokens)
}
