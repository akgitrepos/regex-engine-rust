use regex_engine_rust::compile;

#[test]
fn compile_errors_include_span_and_message() {
    let err = compile("\\q").expect_err("must fail");
    assert!(err.span.start <= err.span.end);
    assert!(!err.message.trim().is_empty());
}

#[test]
fn invalid_patterns_never_panic() {
    let bad_patterns = ["(", "[", "[z-a]", "a|", "|a", "a||b", "\\q", "*a"];

    for pattern in bad_patterns {
        let result = std::panic::catch_unwind(|| compile(pattern));
        assert!(result.is_ok(), "compile panicked for pattern: {pattern}");
        assert!(result.expect("checked").is_err());
    }
}
