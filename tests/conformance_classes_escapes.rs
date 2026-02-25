use regex_engine_rust::{compile, CompileErrorKind, Match};

#[test]
fn class_literals_and_ranges_work() {
    let regex = compile("[a-c]+").expect("compile success");
    assert_eq!(
        regex.find_first("xxabcyy"),
        Some(Match { start: 2, end: 5 })
    );
}

#[test]
fn escaped_class_members_work() {
    let regex = compile("[\\]\\-\\\\]+").expect("compile success");
    assert_eq!(regex.find_first("x]-\\y"), Some(Match { start: 1, end: 4 }));
}

#[test]
fn predefined_classes_use_ascii_semantics() {
    let digit = compile("\\d+").expect("compile success");
    assert_eq!(digit.find_first("x123y"), Some(Match { start: 1, end: 4 }));
    assert_eq!(digit.find_first("x٣y"), None);

    let word = compile("\\w+").expect("compile success");
    assert_eq!(word.find_first("__abc9!"), Some(Match { start: 0, end: 6 }));

    let space = compile("\\s+").expect("compile success");
    assert_eq!(
        space.find_first("x \t\ny"),
        Some(Match { start: 1, end: 4 })
    );
}

#[test]
fn escaped_tab_and_newline_literals_work() {
    let regex = compile("a\\tb\\n").expect("compile success");
    assert!(regex.is_match("zzza\tb\nzzz"));
}

#[test]
fn unknown_escape_is_compile_error() {
    let err = compile("\\q").expect_err("must fail");
    assert_eq!(err.kind, CompileErrorKind::InvalidEscape);
}
