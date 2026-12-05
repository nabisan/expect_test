//! Expect tests: print what the code does, compare it with the expectation
//! written under it, and write the corrected file when they differ.

#[cfg(not(unix))]
compile_error!("expect_test supports Linux and macOS");

mod capture;
mod correct;
mod diff;
mod lex;
mod matcher;
mod runner;
mod sys;

pub use runner::{output, run, show_panic};

#[doc(hidden)]
pub use runner::checkpoint as __checkpoint;

#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Pretty,
    Exact,
}

#[doc(hidden)]
#[derive(Debug)]
pub struct Site {
    pub file: &'static str,
    pub line: u32,
    pub col: u32,
    pub kind: Kind,
    pub body: &'static str,
}

#[macro_export]
macro_rules! expect {
    () => {
        $crate::expect!("")
    };
    ($body:literal) => {{
        static SITE: $crate::Site = $crate::Site {
            file: file!(),
            line: line!(),
            col: column!(),
            kind: $crate::Kind::Pretty,
            body: $body,
        };
        $crate::__checkpoint(&SITE)
    }};
}

#[macro_export]
macro_rules! expect_exact {
    () => {
        $crate::expect_exact!("")
    };
    ($body:literal) => {{
        static SITE: $crate::Site = $crate::Site {
            file: file!(),
            line: line!(),
            col: column!(),
            kind: $crate::Kind::Exact,
            body: $body,
        };
        $crate::__checkpoint(&SITE)
    }};
}

#[macro_export]
macro_rules! main {
    ($($test:ident),+ $(,)?) => {
        fn main() -> ::std::process::ExitCode {
            $crate::run(
                file!(),
                env!("CARGO_MANIFEST_DIR"),
                &[$((stringify!($test), $test as fn())),+],
            )
        }
    };
}
