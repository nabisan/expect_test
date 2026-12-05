use expect_test::{expect, expect_exact};

/* outer /* nested */ expect!("still a comment") */
fn first(s: &str) -> char {
    s.chars().next().unwrap_or('"')
}

fn fills_an_empty_expect() {
    println!("filled");
    expect!();
}

fn empties_a_stale_expect() {
    expect!("nothing is printed");
}

fn multi_line_keeps_relative_indent() {
    if std::hint::black_box(true) {
        println!("bid 100.25 x 3\nask 100.50 x 1\n  sweep");
        expect!("old");
    }
}

fn quotes_choose_the_hashes() {
    println!("say \"#hi\"#");
    expect!();
}

fn exact_bytes() {
    println!("  a");
    expect_exact!("a");
}

fn matching_literal_is_left_alone() {
    println!("kept");
    expect!(
        r"

                kept

        "
    );
}

fn lexer_corner_cases() {
    // expect!("in a comment")
    let s = "expect!(\"in a string\")";
    let q = '\'';
    let r = r##"expect!("raw") "# "##;
    println!("{} {q} {} {}", first("x"), s.len(), r.len());
    expect!();
}

fn loop_with_distinct_outputs() {
    for i in 0..3 {
        println!("i={}", i % 2);
        expect!("i=0");
    }
}

fn never_reached() {
    if std::env::var_os("EXPECT_TEST_NEVER").is_some() {
        expect!("x");
    }
}

fn trailing_output() {
    println!("first");
    expect!("first");
    if std::hint::black_box(true) {
        println!("left over");
    }
}

expect_test::main!(
    fills_an_empty_expect,
    empties_a_stale_expect,
    multi_line_keeps_relative_indent,
    quotes_choose_the_hashes,
    exact_bytes,
    matching_literal_is_left_alone,
    lexer_corner_cases,
    loop_with_distinct_outputs,
    never_reached,
    trailing_output,
);
