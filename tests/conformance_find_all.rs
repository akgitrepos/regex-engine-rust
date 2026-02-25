use regex_engine_rust::{compile, Match};

#[test]
fn find_all_returns_non_overlapping_matches() {
    let regex = compile("aba|ab").expect("compile success");
    let matches: Vec<Match> = regex.find_all("ababa").collect();
    assert_eq!(matches, vec![Match { start: 0, end: 3 }]);
}

#[test]
fn find_all_advances_after_non_empty_match() {
    let regex = compile("ab").expect("compile success");
    let matches: Vec<Match> = regex.find_all("abab").collect();
    assert_eq!(
        matches,
        vec![Match { start: 0, end: 2 }, Match { start: 2, end: 4 }]
    );
}

#[test]
fn find_all_advances_on_zero_length_match() {
    let regex = compile("a*").expect("compile success");
    let matches: Vec<Match> = regex.find_all("bbb").collect();
    assert_eq!(
        matches,
        vec![
            Match { start: 0, end: 0 },
            Match { start: 1, end: 1 },
            Match { start: 2, end: 2 },
            Match { start: 3, end: 3 },
        ]
    );
}
