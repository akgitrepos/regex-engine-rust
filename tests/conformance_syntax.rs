use regex_engine_rust::{parse_pattern, CompileErrorKind};

#[test]
fn parser_enforces_precedence_rules() {
    let ast = parse_pattern("ab|cd").expect("parse success");
    let rendered = format!("{ast:?}");
    assert!(rendered.contains("Alt"));
    assert!(rendered.contains("Concat"));
}

#[test]
fn unmatched_delimiters_fail_compile() {
    let err = parse_pattern("(ab").expect_err("must fail");
    assert_eq!(err.kind, CompileErrorKind::UnmatchedParen);

    let err = parse_pattern("[ab").expect_err("must fail");
    assert_eq!(err.kind, CompileErrorKind::UnmatchedClass);
}

#[test]
fn invalid_class_range_fails_compile() {
    let err = parse_pattern("[z-a]").expect_err("must fail");
    assert_eq!(err.kind, CompileErrorKind::InvalidRange);
}

#[test]
fn quantifier_without_target_fails_compile() {
    let err = parse_pattern("*a").expect_err("must fail");
    assert_eq!(err.kind, CompileErrorKind::QuantifierWithoutAtom);
}

#[test]
fn empty_alternation_edges_fail_compile() {
    let trailing = parse_pattern("a|").expect_err("must fail");
    assert_eq!(trailing.kind, CompileErrorKind::EmptyAlternation);

    let leading = parse_pattern("|a").expect_err("must fail");
    assert_eq!(leading.kind, CompileErrorKind::EmptyAlternation);

    let middle = parse_pattern("a||b").expect_err("must fail");
    assert_eq!(middle.kind, CompileErrorKind::EmptyAlternation);
}
