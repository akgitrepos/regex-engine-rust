use criterion::{black_box, criterion_group, criterion_main, Criterion};
use regex_engine_rust::compile;

fn bench_is_match(c: &mut Criterion) {
    let text = "abc123_xyz abc123_xyz abc123_xyz abc123_xyz abc123_xyz";

    c.bench_function("is_match literal", |b| {
        let re = compile("abc123").expect("valid pattern");
        b.iter(|| black_box(re.is_match(black_box(text))));
    });

    c.bench_function("is_match class plus", |b| {
        let re = compile("[a-z]+\\d+").expect("valid pattern");
        b.iter(|| black_box(re.is_match(black_box(text))));
    });

    c.bench_function("is_match anchored", |b| {
        let re = compile("^abc123_xyz").expect("valid pattern");
        b.iter(|| black_box(re.is_match(black_box(text))));
    });
}

fn bench_find_first(c: &mut Criterion) {
    let text = "zzzzzzzzzzzzzzzzzzzzabc123xyzzzzzzzzzzzzzzzzzzz";
    c.bench_function("find_first mixed pattern", |b| {
        let re = compile("[a-z]+\\d+[a-z]+$").expect("valid pattern");
        b.iter(|| black_box(re.find_first(black_box(text))));
    });
}

fn bench_find_all(c: &mut Criterion) {
    let text = "ab ab ab ab ab ab ab ab ab ab ab";
    c.bench_function("find_all repeated", |b| {
        let re = compile("ab").expect("valid pattern");
        b.iter(|| {
            let matches: Vec<_> = re.find_all(black_box(text)).collect();
            black_box(matches)
        });
    });
}

criterion_group!(benches, bench_is_match, bench_find_first, bench_find_all);
criterion_main!(benches);
