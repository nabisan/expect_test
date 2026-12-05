use expect_test::expect;

fn passes() {
    println!("pass");
    expect!("pass");
}

fn passes_too() {
    println!("a\nb");
    expect!(
        r"
        a
        b
        "
    );
}

expect_test::main!(passes, passes_too);
