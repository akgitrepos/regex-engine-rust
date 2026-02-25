use regex_engine_rust::{compile, Match};

#[test]
fn start_anchor_matches_only_at_start_of_input() {
    let regex = compile("^ab").expect("compile success");
    assert_eq!(regex.find_first("abx"), Some(Match { start: 0, end: 2 }));
    assert_eq!(regex.find_first("zab"), None);
}

#[test]
fn end_anchor_matches_only_at_end_of_input() {
    let regex = compile("ab$").expect("compile success");
    assert_eq!(regex.find_first("zab"), Some(Match { start: 1, end: 3 }));
    assert_eq!(regex.find_first("abz"), None);
}

#[test]
fn anchors_are_not_multiline_in_v1() {
    let regex = compile("^a$").expect("compile success");
    assert!(regex.is_match("a"));
    assert!(!regex.is_match("a\n"));
    assert!(!regex.is_match("\na"));
}
