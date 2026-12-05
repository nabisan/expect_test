use expect_test::{expect, show_panic};

fn panics_midway() {
    println!("before");
    expect!("before");
    println!("partial state");
    assert!(
        std::hint::black_box(false),
        "book crossed: bid 101 > ask 100"
    );
    expect!("unreached");
}

fn shows_a_panic() {
    show_panic(|| panic!("explicit"));
    expect!("panicked: explicit");
}

expect_test::main!(panics_midway, shows_a_panic);
