use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::fs;
use std::io;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::process;

use crate::lex::{self, Source};
use crate::{Kind, Site, diff, matcher};

#[derive(Debug)]
struct Hits {
    site: &'static Site,
    outputs: Vec<String>,
}

#[derive(Debug, Default)]
pub(crate) struct Results {
    hits: Vec<Hits>,
    index: HashMap<(&'static str, u32, u32), usize>,
    pub(crate) trailing: Vec<(&'static str, String)>,
}

impl Results {
    pub(crate) fn add(&mut self, site: &'static Site, output: String) {
        let key = (site.file, site.line, site.col);
        let i = *self.index.entry(key).or_insert_with(|| {
            self.hits.push(Hits {
                site,
                outputs: Vec::new(),
            });
            self.hits.len() - 1
        });
        if !self.hits[i].outputs.contains(&output) {
            self.hits[i].outputs.push(output);
        }
    }

    pub(crate) fn files(&self, main: &'static str) -> Vec<&'static str> {
        let mut out = vec![main];
        for h in &self.hits {
            if !out.contains(&h.site.file) {
                out.push(h.site.file);
            }
        }
        out
    }
}

#[derive(Debug)]
pub(crate) struct Options<'a> {
    pub(crate) manifest_dir: &'a str,
    pub(crate) main: &'a str,
    pub(crate) filtered: bool,
    pub(crate) update: bool,
    pub(crate) color: bool,
}

#[derive(Debug, Default)]
pub(crate) struct Tally {
    pub(crate) hard: usize,
    pub(crate) corrected: usize,
}

fn resolve(file: &str, manifest_dir: &str) -> PathBuf {
    let p = Path::new(file);
    if p.is_absolute() {
        return p.to_path_buf();
    }
    Path::new(manifest_dir)
        .ancestors()
        .map(|d| d.join(p))
        .find(|c| c.is_file())
        .unwrap_or_else(|| Path::new(manifest_dir).join(p))
}

fn replace(path: &Path, contents: &str) -> io::Result<()> {
    let name = path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let tmp = path.with_file_name(format!(".{name}.{}.tmp", process::id()));
    fs::write(&tmp, contents)?;
    fs::rename(&tmp, path)
}

fn checked(kind: Kind, text: &str, output: &str, at: &str) {
    assert!(
        lex::value(text).is_some_and(|v| matcher::check(kind, &v, output)),
        "expect_test: the correction at {at} does not match its own output"
    );
}

fn trailing(
    source: &Source<'_>,
    sites: &[(u32, u32, &str)],
    r: &Results,
    file: &str,
    fixes: &mut Vec<(Range<usize>, String)>,
    out: &mut String,
) -> usize {
    let mac = if sites.iter().any(|s| s.2 == "expect") {
        "expect"
    } else {
        "expect_test::expect"
    };
    let mut hard = 0;
    for (name, output) in &r.trailing {
        let Some(tail) = source.fn_tail(name) else {
            let _ = writeln!(
                out,
                "{name}: output after the last expect!, fn {name} not found in {file}:\n{output}"
            );
            hard += 1;
            continue;
        };
        let indent = format!("{}    ", tail.indent);
        let col = indent.chars().count() + mac.len() + 2;
        let body = matcher::body(Kind::Pretty, std::slice::from_ref(output), &indent, col);
        checked(Kind::Pretty, &body, output, name);
        if let Some(at) = tail.semicolon {
            fixes.push((at..at, ";".to_owned()));
        }
        let text = if tail.own_line {
            format!("{indent}{mac}!({body});\n")
        } else {
            format!(" {mac}!({body}); ")
        };
        fixes.push((tail.at..tail.at, text));
    }
    hard
}

fn splice(src: &str, fixes: &mut [(Range<usize>, String)], file: &str) -> String {
    fixes.sort_by_key(|f| f.0.start);
    let mut next = String::with_capacity(src.len());
    let mut pos = 0;
    for (span, text) in fixes.iter() {
        assert!(
            span.start >= pos,
            "expect_test: overlapping corrections in {file}"
        );
        next.push_str(&src[pos..span.start]);
        next.push_str(text);
        pos = span.end;
    }
    next.push_str(&src[pos..]);
    next
}

pub(crate) fn evaluate(file: &str, r: &Results, opt: &Options<'_>, out: &mut String) -> Tally {
    let mut t = Tally::default();
    let path = resolve(file, opt.manifest_dir);
    let src = match fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) => {
            let _ = writeln!(out, "{file}: {e}");
            t.hard += 1;
            return t;
        }
    };
    let source = Source::new(&src);
    let mut fixes: Vec<(Range<usize>, String)> = Vec::new();
    let mut seen = HashSet::new();
    for h in r.hits.iter().filter(|h| h.site.file == file) {
        let s = h.site;
        let at = format!("{file}:{}:{}", s.line, s.col);
        seen.insert((s.line, s.col));
        let name = match s.kind {
            Kind::Pretty => "expect",
            Kind::Exact => "expect_exact",
        };
        let Some(lit) = source
            .literal_at(s.line, s.col)
            .filter(|l| l.name == name && l.value == s.body)
        else {
            let _ = writeln!(
                out,
                "{at}: source differs from the build (rebuild), or {name}! is inside another macro"
            );
            t.hard += 1;
            return t;
        };
        if h.outputs.iter().all(|o| matcher::check(s.kind, s.body, o)) {
            continue;
        }
        let text = matcher::body(s.kind, &h.outputs, lit.indent, lit.col);
        if let [one] = &h.outputs[..] {
            checked(s.kind, &text, one, &at);
        }
        fixes.push((lit.inner, text));
    }
    let sites = source.sites();
    if file == opt.main {
        t.hard += trailing(&source, &sites, r, file, &mut fixes, out);
    }
    if !opt.filtered {
        for (line, col, _) in sites.iter().filter(|s| !seen.contains(&(s.0, s.1))) {
            let _ = writeln!(out, "{file}:{line}:{col}: expect! not reached");
            t.hard += 1;
        }
    }
    let next = splice(&src, &mut fixes, file);
    let corrected = PathBuf::from(format!("{}.corrected", path.display()));
    if next == src {
        let _ = fs::remove_file(&corrected);
        return t;
    }
    let (target, label) = if opt.update {
        (path.clone(), file.to_owned())
    } else {
        (corrected, format!("{file}.corrected"))
    };
    if let Err(e) = replace(&target, &next) {
        let _ = writeln!(out, "{}: {e}", target.display());
        t.hard += 1;
        return t;
    }
    out.push_str(&diff::unified(&src, &next, file, &label, opt.color));
    t.corrected += fixes.len();
    t
}
