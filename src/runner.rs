use std::any::Any;
use std::cell::{Cell, RefCell};
use std::env;
use std::fmt::Write as _;
use std::fs::File;
use std::io::{self, IsTerminal, Write};
use std::ops::Range;
use std::panic::{self, AssertUnwindSafe};
use std::process::ExitCode;
use std::sync::Once;

use crate::capture::{self, Capture};
use crate::correct::{self, Options, Results, Tally};
use crate::{Site, matcher};

#[derive(Debug)]
struct Live {
    tmp: File,
    last: u64,
    hits: Vec<(&'static Site, Range<u64>)>,
}

thread_local! {
    static LIVE: RefCell<Option<Live>> = const { RefCell::new(None) };
    static PANIC: RefCell<Option<String>> = const { RefCell::new(None) };
    static IN_TEST: Cell<bool> = const { Cell::new(false) };
}

fn mark(l: &mut Live) -> Range<u64> {
    capture::flush().expect("expect_test: flush");
    let p = capture::pos(&l.tmp).expect("expect_test: capture position");
    let r = l.last..p;
    l.last = p;
    r
}

pub fn checkpoint(site: &'static Site) {
    LIVE.with_borrow_mut(|l| {
        let l = l.as_mut().expect("expect! outside a running test");
        let r = mark(l);
        l.hits.push((site, r));
    });
}

pub fn output() -> String {
    LIVE.with_borrow_mut(|l| {
        let l = l.as_mut().expect("output() outside a running test");
        let r = mark(l);
        capture::read(&l.tmp, r).expect("expect_test: read capture")
    })
}

fn message(p: &(dyn Any + Send)) -> &str {
    p.downcast_ref::<&str>()
        .copied()
        .or_else(|| p.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("Box<dyn Any>")
}

pub fn show_panic(f: impl FnOnce()) {
    let r = panic::catch_unwind(AssertUnwindSafe(f));
    PANIC.take();
    match r {
        Ok(()) => println!("did not panic"),
        Err(p) => println!("panicked: {}", message(p.as_ref())),
    }
}

fn install_hook() {
    static HOOK: Once = Once::new();
    HOOK.call_once(|| {
        let prev = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            if !IN_TEST.get() {
                return prev(info);
            }
            let msg = info.payload_as_str().unwrap_or("Box<dyn Any>");
            PANIC.set(Some(match info.location() {
                Some(l) => format!("{msg} at {}:{}:{}", l.file(), l.line(), l.column()),
                None => msg.to_owned(),
            }));
        }));
    });
}

#[derive(Debug, Default)]
struct Args {
    filters: Vec<String>,
    skip: Vec<String>,
    exact: bool,
    list: bool,
    ignored: bool,
}

impl Args {
    fn parse(mut it: impl Iterator<Item = String>) -> Args {
        let mut a = Args::default();
        while let Some(s) = it.next() {
            match s.as_str() {
                "--list" => a.list = true,
                "--exact" => a.exact = true,
                "--ignored" => a.ignored = true,
                "--skip" => a.skip.extend(it.next()),
                "--format" | "--test-threads" | "--color" | "--logfile" | "--shuffle-seed"
                | "-Z" => {
                    it.next();
                }
                f if f.starts_with('-') => {}
                f => a.filters.push(f.to_owned()),
            }
        }
        a
    }

    fn filtered(&self) -> bool {
        self.ignored || !self.filters.is_empty() || !self.skip.is_empty()
    }

    fn selects(&self, name: &str) -> bool {
        let hit = |f: &String| {
            if self.exact {
                name == f
            } else {
                name.contains(f.as_str())
            }
        };
        !self.ignored
            && !self.skip.iter().any(|s| name.contains(s.as_str()))
            && (self.filters.is_empty() || self.filters.iter().any(hit))
    }
}

fn flag(name: &str) -> bool {
    env::var(name).is_ok_and(|v| !v.is_empty() && v != "0")
}

#[derive(Debug)]
struct Ran {
    hits: Vec<(&'static Site, String)>,
    rest: String,
    panic: Option<String>,
}

fn run_one(capture: &Capture, f: fn()) -> io::Result<Ran> {
    let start = capture.begin()?;
    LIVE.set(Some(Live {
        tmp: capture.file()?,
        last: start,
        hits: Vec::new(),
    }));
    IN_TEST.set(true);
    let r = panic::catch_unwind(f);
    IN_TEST.set(false);
    let live = LIVE.take();
    let end = capture.end()?;
    let Some(live) = live else {
        return Err(io::Error::other("expect_test: test state lost"));
    };
    let mut hits = Vec::with_capacity(live.hits.len());
    for (site, range) in live.hits {
        hits.push((site, capture.read(range)?));
    }
    Ok(Ran {
        hits,
        rest: capture.read(live.last..end)?,
        panic: r
            .is_err()
            .then(|| PANIC.take().unwrap_or_else(|| "panicked".to_owned())),
    })
}

pub fn run(file: &'static str, manifest_dir: &str, tests: &[(&'static str, fn())]) -> ExitCode {
    let args = Args::parse(env::args().skip(1));
    if args.list {
        for (name, _) in tests {
            println!("{name}: test");
        }
        return ExitCode::SUCCESS;
    }
    for (i, (name, _)) in tests.iter().enumerate() {
        assert!(
            tests[..i].iter().all(|(n, _)| n != name),
            "expect_test: {name} listed twice in main!"
        );
    }
    install_hook();
    let capture = Capture::new().expect("expect_test: create the capture file");
    let mut results = Results::default();
    let mut report = String::new();
    let (mut passed, mut failed, mut panics) = (0, 0, 0);
    for (name, f) in tests.iter().filter(|(n, _)| args.selects(n)) {
        print!("test {name} ... ");
        let _ = io::stdout().flush();
        let ran = run_one(&capture, *f).expect("expect_test: capture");
        let mut ok = true;
        for (site, out) in ran.hits {
            ok &= matcher::check(site.kind, site.body, &out);
            results.add(site, out);
        }
        if let Some(p) = ran.panic {
            ok = false;
            panics += 1;
            let _ = write!(
                report,
                "\n---- {name} panicked: {p}\noutput since the last expect!:\n{}",
                ran.rest
            );
        } else if !matcher::normalize(&ran.rest).is_empty() {
            ok = false;
            results.trailing.push((name, ran.rest));
        }
        if ok {
            passed += 1;
            println!("ok");
        } else {
            failed += 1;
            println!("FAILED");
        }
    }
    let update = flag("UPDATE_EXPECT");
    let opt = Options {
        manifest_dir,
        main: file,
        filtered: args.filtered(),
        update,
        color: !flag("NO_COLOR") && (flag("FORCE_COLOR") || io::stdout().is_terminal()),
    };
    let mut tally = Tally::default();
    let mut files = String::new();
    for f in results.files(file) {
        let t = correct::evaluate(f, &results, &opt, &mut files);
        tally.hard += t.hard;
        tally.corrected += t.corrected;
    }
    print!("{report}");
    if !files.is_empty() {
        print!("\n{files}");
    }
    let ok = panics == 0 && tally.hard == 0 && (update || tally.corrected == 0);
    println!(
        "\ntest result: {}. {passed} passed; {failed} failed{}",
        if ok { "ok" } else { "FAILED" },
        if update && tally.corrected > 0 {
            format!("; {} updated in place", tally.corrected)
        } else {
            String::new()
        }
    );
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
