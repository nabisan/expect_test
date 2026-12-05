use std::fs::File;
use std::io::{self, Write};
use std::os::fd::AsFd;

use expect_test::{expect, expect_exact, output, show_panic};

fn checkpoints_see_only_new_output() {
    println!("one");
    expect!("one");
    println!("two");
    println!("three");
    expect!(
        r"
        two
        three
        "
    );
}

fn pretty_ignores_indent_and_blank_edges() {
    println!("\n\n   a\n     b\n\n");
    expect!(
        r"
        a
          b
        "
    );
}

fn exact_keeps_every_byte() {
    print!("  x\n\ny  ");
    expect_exact!(
        r"  x

y  "
    );
}

fn streams_interleave_in_write_order() {
    println!("stdout");
    eprintln!("stderr");
    let mut raw = File::from(io::stdout().as_fd().try_clone_to_owned().unwrap());
    raw.write_all(b"write(2) on fd 1\n").unwrap();
    println!("stdout again");
    expect!(
        r"
        stdout
        stderr
        write(2) on fd 1
        stdout again
        "
    );
}

fn output_returns_and_consumes() {
    println!("order 7 at 0x7f3a");
    let s = output();
    print!("{}", s.replace("0x7f3a", "ADDR"));
    expect!("order 7 at ADDR");
}

fn show_panic_prints_the_message() {
    show_panic(|| panic!("fill {} > open {}", 5, 1));
    show_panic(|| {});
    expect!(
        r"
        panicked: fill 5 > open 1
        did not panic
        "
    );
}

fn same_output_in_a_loop_passes() {
    for _ in 0..3 {
        println!("tick");
        expect!("tick");
    }
}

fn print_without_newline_is_flushed() {
    print!("partial");
    expect!("partial");
}

expect_test::main!(
    checkpoints_see_only_new_output,
    pretty_ignores_indent_and_blank_edges,
    exact_keeps_every_byte,
    streams_interleave_in_write_order,
    output_returns_and_consumes,
    show_panic_prints_the_message,
    same_output_in_a_loop_passes,
    print_without_newline_is_flushed,
);
