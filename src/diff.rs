use std::fmt::Write;

const CONTEXT: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    Eq(usize, usize),
    Del(usize),
    Ins(usize),
}

fn signed(n: usize) -> isize {
    isize::try_from(n).unwrap_or(isize::MAX)
}

fn unsigned(n: isize) -> usize {
    usize::try_from(n).unwrap_or(0)
}

fn search(old: &[&str], new: &[&str]) -> Vec<Vec<isize>> {
    let (rows, cols) = (signed(old.len()), signed(new.len()));
    let span = rows + cols;
    let at = |diag: isize| unsigned(diag + span);
    let mut front = vec![0isize; unsigned(2 * span + 2)];
    let mut trace = Vec::new();
    for depth in 0..=span {
        trace.push(front[at(-depth)..=at(depth)].to_vec());
        for diag in (-depth..=depth).step_by(2) {
            let down =
                diag == -depth || (diag != depth && front[at(diag - 1)] < front[at(diag + 1)]);
            let mut row = if down {
                front[at(diag + 1)]
            } else {
                front[at(diag - 1)] + 1
            };
            let mut col = row - diag;
            while row < rows && col < cols && old[unsigned(row)] == new[unsigned(col)] {
                row += 1;
                col += 1;
            }
            front[at(diag)] = row;
            if row >= rows && col >= cols {
                return trace;
            }
        }
    }
    trace
}

fn ops(old: &[&str], new: &[&str]) -> Vec<Op> {
    let (mut row, mut col) = (signed(old.len()), signed(new.len()));
    let mut out = Vec::new();
    for (depth, front) in search(old, new).iter().enumerate().rev() {
        let depth = signed(depth);
        let (prev_row, prev_col) = if depth == 0 {
            (0, 0)
        } else {
            let get = |diag: isize| front[unsigned(diag + depth)];
            let diag = row - col;
            let prev = if diag == -depth || (diag != depth && get(diag - 1) < get(diag + 1)) {
                diag + 1
            } else {
                diag - 1
            };
            (get(prev), get(prev) - prev)
        };
        while row > prev_row && col > prev_col {
            row -= 1;
            col -= 1;
            out.push(Op::Eq(unsigned(row), unsigned(col)));
        }
        if depth > 0 {
            out.push(if row == prev_row {
                Op::Ins(unsigned(prev_col))
            } else {
                Op::Del(unsigned(prev_row))
            });
        }
        (row, col) = (prev_row, prev_col);
    }
    out.reverse();
    out
}

pub(crate) fn unified(old: &str, new: &str, from: &str, to: &str, color: bool) -> String {
    let a: Vec<&str> = old.lines().collect();
    let b: Vec<&str> = new.lines().collect();
    let ops = ops(&a, &b);
    let paint = |code: &str, s: &str| {
        if color {
            format!("\x1b[{code}m{s}\x1b[0m")
        } else {
            s.to_owned()
        }
    };
    let mut out = format!("--- {from}\n+++ {to}\n");
    let changed: Vec<usize> = (0..ops.len())
        .filter(|&i| !matches!(ops[i], Op::Eq(..)))
        .collect();
    let mut c = 0;
    while c < changed.len() {
        let start = changed[c].saturating_sub(CONTEXT);
        let mut last = changed[c];
        while c + 1 < changed.len() && changed[c + 1] <= last + 2 * CONTEXT + 1 {
            c += 1;
            last = changed[c];
        }
        c += 1;
        let end = (last + CONTEXT + 1).min(ops.len());
        let hunk = &ops[start..end];
        let a_start = hunk.iter().find_map(|op| match *op {
            Op::Eq(i, _) | Op::Del(i) => Some(i),
            Op::Ins(_) => None,
        });
        let b_start = hunk.iter().find_map(|op| match *op {
            Op::Eq(_, j) | Op::Ins(j) => Some(j),
            Op::Del(_) => None,
        });
        let a_len = hunk.iter().filter(|op| !matches!(op, Op::Ins(_))).count();
        let b_len = hunk.iter().filter(|op| !matches!(op, Op::Del(_))).count();
        let header = format!(
            "@@ -{},{a_len} +{},{b_len} @@",
            a_start.map_or(0, |i| i + 1),
            b_start.map_or(0, |j| j + 1)
        );
        let _ = writeln!(out, "{}", paint("36", &header));
        for op in hunk {
            let _ = match *op {
                Op::Eq(i, _) => writeln!(out, " {}", a[i]),
                Op::Del(i) => writeln!(out, "{}", paint("31", &format!("-{}", a[i]))),
                Op::Ins(j) => writeln!(out, "{}", paint("32", &format!("+{}", b[j]))),
            };
        }
    }
    out
}
