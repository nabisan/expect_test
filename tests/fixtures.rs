use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use expect_test::expect;

const DIR: &str = env!("CARGO_MANIFEST_DIR");

fn source(name: &str) -> PathBuf {
    Path::new(DIR).join("examples").join(format!("{name}.rs"))
}

fn corrected(name: &str) -> PathBuf {
    Path::new(DIR)
        .join("examples")
        .join(format!("{name}.rs.corrected"))
}

fn command(name: &str, args: &[&str]) -> Command {
    let exe = env::current_exe().unwrap();
    let bin = exe
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("examples")
        .join(name);
    assert!(bin.is_file(), "{} missing: run cargo test", bin.display());
    let mut c = Command::new(bin);
    c.args(args)
        .current_dir(DIR)
        .env("NO_COLOR", "1")
        .env_remove("FORCE_COLOR")
        .env_remove("UPDATE_EXPECT")
        .env_remove("EXPECT_TEST_NEVER");
    c
}

fn show(c: &mut Command) {
    let out = c.output().unwrap();
    print!("{}", String::from_utf8_lossy(&out.stdout));
    print!("{}", String::from_utf8_lossy(&out.stderr));
    println!("exit {}", out.status.code().unwrap_or(-1));
}

fn take(path: &Path) -> Option<String> {
    let s = fs::read_to_string(path).ok()?;
    fs::remove_file(path).unwrap();
    Some(s)
}

struct Restore(PathBuf, String);

impl Drop for Restore {
    fn drop(&mut self) {
        fs::write(&self.0, &self.1).unwrap();
    }
}

fn corrections_are_reported_as_a_diff() {
    show(&mut command("fixture_corrections", &[]));
    take(&corrected("fixture_corrections")).unwrap();
    expect!(
        r###"
        test fills_an_empty_expect ... FAILED
        test empties_a_stale_expect ... FAILED
        test multi_line_keeps_relative_indent ... FAILED
        test quotes_choose_the_hashes ... FAILED
        test exact_bytes ... FAILED
        test matching_literal_is_left_alone ... ok
        test lexer_corner_cases ... FAILED
        test loop_with_distinct_outputs ... FAILED
        test never_reached ... ok
        test trailing_output ... FAILED

        examples/fixture_corrections.rs:63:9: expect! not reached
        --- examples/fixture_corrections.rs
        +++ examples/fixture_corrections.rs.corrected
        @@ -7,28 +7,41 @@

         fn fills_an_empty_expect() {
             println!("filled");
        -    expect!();
        +    expect!("filled");
         }

         fn empties_a_stale_expect() {
        -    expect!("nothing is printed");
        +    expect!();
         }

         fn multi_line_keeps_relative_indent() {
             if std::hint::black_box(true) {
                 println!("bid 100.25 x 3\nask 100.50 x 1\n  sweep");
        -        expect!("old");
        +        expect!(
        +            r"
        +            bid 100.25 x 3
        +            ask 100.50 x 1
        +              sweep
        +            "
        +        );
             }
         }

         fn quotes_choose_the_hashes() {
             println!("say \"#hi\"#");
        -    expect!();
        +    expect!(
        +        r##"
        +        say "#hi"#
        +        "##
        +    );
         }

         fn exact_bytes() {
             println!("  a");
        -    expect_exact!("a");
        +    expect_exact!(
        +        r"  a
        +"
        +    );
         }

         fn matching_literal_is_left_alone() {
        @@ -48,13 +61,21 @@
             let q = '\'';
             let r = r##"expect!("raw") "# "##;
             println!("{} {q} {} {}", first("x"), s.len(), r.len());
        -    expect!();
        +    expect!("x ' 22 18");
         }

         fn loop_with_distinct_outputs() {
             for i in 0..3 {
                 println!("i={}", i % 2);
        -        expect!("i=0");
        +        expect!(
        +            r"
        +            CR expect_test: 2 different outputs
        +            =====
        +            i=0
        +            =====
        +            i=1
        +            "
        +        );
             }
         }

        @@ -70,6 +91,7 @@
             if std::hint::black_box(true) {
                 println!("left over");
             }
        +    expect!("left over");
         }

         expect_test::main!(

        test result: FAILED. 2 passed; 8 failed
        exit 1
        "###
    );
}

fn panic_reports_message_and_pending_output() {
    show(&mut command("fixture_panic", &[]));
    println!(
        "corrected written: {}",
        take(&corrected("fixture_panic")).is_some()
    );
    expect!(
        r"
        test panics_midway ... FAILED
        test shows_a_panic ... ok

        ---- panics_midway panicked: book crossed: bid 101 > ask 100 at examples/fixture_panic.rs:7:5
        output since the last expect!:
        partial state

        examples/fixture_panic.rs:11:5: expect! not reached

        test result: FAILED. 1 passed; 1 failed
        exit 1
        corrected written: false
        "
    );
}

fn passing_run_removes_a_stale_corrected() {
    fs::write(corrected("fixture_pass"), "stale").unwrap();
    show(&mut command("fixture_pass", &[]));
    println!("corrected left: {}", corrected("fixture_pass").exists());
    expect!(
        r"
        test passes ... ok
        test passes_too ... ok

        test result: ok. 2 passed; 0 failed
        exit 0
        corrected left: false
        "
    );
}

fn filter_runs_one_test_and_skips_the_reach_check() {
    show(&mut command(
        "fixture_corrections",
        &["--exact", "fills_an_empty_expect"],
    ));
    take(&corrected("fixture_corrections")).unwrap();
    expect!(
        r#"
        test fills_an_empty_expect ... FAILED

        --- examples/fixture_corrections.rs
        +++ examples/fixture_corrections.rs.corrected
        @@ -7,7 +7,7 @@

         fn fills_an_empty_expect() {
             println!("filled");
        -    expect!();
        +    expect!("filled");
         }

         fn empties_a_stale_expect() {

        test result: FAILED. 0 passed; 1 failed
        exit 1
        "#
    );
}

fn list_prints_names() {
    show(&mut command("fixture_pass", &["--list"]));
    expect!(
        r"
        passes: test
        passes_too: test
        exit 0
        "
    );
}

fn edited_source_writes_nothing() {
    let path = source("fixture_pass");
    let original = fs::read_to_string(&path).unwrap();
    let _restore = Restore(path.clone(), original.clone());
    fs::write(
        &path,
        original.replace("expect!(\"pass\")", "expect!(\"pass!\")"),
    )
    .unwrap();
    show(&mut command("fixture_pass", &[]));
    println!(
        "corrected written: {}",
        take(&corrected("fixture_pass")).is_some()
    );
    expect!(
        r"
        test passes ... ok
        test passes_too ... ok

        examples/fixture_pass.rs:5:5: source differs from the build (rebuild), or expect! is inside another macro

        test result: FAILED. 2 passed; 0 failed
        exit 1
        corrected written: false
        "
    );
}

fn two_runners_leave_one_whole_file() {
    command("fixture_corrections", &[]).output().unwrap();
    let alone = take(&corrected("fixture_corrections")).unwrap();
    let spawn = || -> Child {
        command("fixture_corrections", &[])
            .stdout(Stdio::null())
            .spawn()
            .unwrap()
    };
    let (mut a, mut b) = (spawn(), spawn());
    a.wait().unwrap();
    b.wait().unwrap();
    let both = take(&corrected("fixture_corrections")).unwrap();
    println!("same as a single run: {}", alone == both);
    expect!("same as a single run: true");
}

fn update_expect_rewrites_the_source() {
    command("fixture_corrections", &[]).output().unwrap();
    let want = take(&corrected("fixture_corrections")).unwrap();
    let path = source("fixture_corrections");
    let _restore = Restore(path.clone(), fs::read_to_string(&path).unwrap());
    let out = command("fixture_corrections", &[])
        .env("UPDATE_EXPECT", "1")
        .output()
        .unwrap();
    let report = String::from_utf8_lossy(&out.stdout);
    println!("{}", report.lines().last().unwrap());
    println!("exit {}", out.status.code().unwrap_or(-1));
    println!(
        "source equals .corrected: {}",
        fs::read_to_string(&path).unwrap() == want
    );
    println!(
        "corrected written: {}",
        corrected("fixture_corrections").exists()
    );
    expect!(
        r"
        test result: FAILED. 2 passed; 8 failed; 8 updated in place
        exit 1
        source equals .corrected: true
        corrected written: false
        "
    );
}

expect_test::main!(
    corrections_are_reported_as_a_diff,
    panic_reports_message_and_pending_output,
    passing_run_removes_a_stale_corrected,
    filter_runs_one_test_and_skips_the_reach_check,
    list_prints_names,
    edited_source_writes_nothing,
    two_runners_leave_one_whole_file,
    update_expect_rewrites_the_source,
);
