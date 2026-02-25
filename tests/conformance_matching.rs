use regex_engine_rust::{compile, Match};

#[test]
fn literals_concat_and_alternation_work() {
    let regex = compile("ab|cd").expect("compile success");
    assert!(regex.is_match("xxabyy"));
    assert!(regex.is_match("xxcdyy"));
    assert!(!regex.is_match("xxadyy"));
}

#[test]
fn find_first_is_leftmost_then_longest() {
    let regex = compile("a|ab").expect("compile success");
    assert_eq!(regex.find_first("zab"), Some(Match { start: 1, end: 3 }));
}

#[test]
fn quantifiers_are_greedy_in_v1() {
    let regex = compile("ab*").expect("compile success");
    assert_eq!(regex.find_first("abbbx"), Some(Match { start: 0, end: 4 }));
}

#[test]
fn dot_matches_any_non_newline_code_unit() {
    let regex = compile("a.b").expect("compile success");
    assert!(regex.is_match("axb"));
    assert!(!regex.is_match("a\nb"));
}
