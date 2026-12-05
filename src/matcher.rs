use crate::Kind;

pub(crate) fn normalize(s: &str) -> Vec<&str> {
    let lines: Vec<&str> = s.split('\n').map(str::trim_end).collect();
    let Some(first) = lines.iter().position(|l| !l.is_empty()) else {
        return Vec::new();
    };
    let last = lines.iter().rposition(|l| !l.is_empty()).unwrap_or(first);
    let lines = &lines[first..=last];
    let indent = lines
        .iter()
        .filter(|l| !l.is_empty())
        .map(|l| l.len() - l.trim_start_matches([' ', '\t']).len())
        .min()
        .unwrap_or(0);
    lines
        .iter()
        .map(|l| if l.is_empty() { l } else { &l[indent..] })
        .collect()
}

pub(crate) fn check(kind: Kind, expected: &str, actual: &str) -> bool {
    match kind {
        Kind::Pretty => normalize(expected) == normalize(actual),
        Kind::Exact => expected == actual,
    }
}

const MAX_WIDTH: usize = 100;

pub(crate) fn body(kind: Kind, outputs: &[String], indent: &str, col: usize) -> String {
    let lit = literal(kind, outputs, indent);
    if lit.contains('\n') || col + lit.chars().count() + 2 > MAX_WIDTH {
        format!("\n{indent}    {lit}\n{indent}")
    } else {
        lit
    }
}

fn literal(kind: Kind, outputs: &[String], indent: &str) -> String {
    if let [one] = outputs {
        return match kind {
            Kind::Pretty => pretty(&normalize(one), indent),
            Kind::Exact => exact(one),
        };
    }
    let mut lines = vec![format!(
        "CR expect_test: {} different outputs",
        outputs.len()
    )];
    for o in outputs {
        lines.push("=====".to_owned());
        match kind {
            Kind::Pretty => lines.extend(normalize(o).into_iter().map(str::to_owned)),
            Kind::Exact => lines.extend(o.split('\n').map(str::to_owned)),
        }
    }
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    raw_block(&lines, indent)
}

fn pretty(lines: &[&str], indent: &str) -> String {
    match lines {
        [] => String::new(),
        _ if lines.iter().any(|l| l.contains('\r')) => format!("{:?}", lines.join("\n")),
        [one] if !one.contains(['"', '\\']) => format!("\"{one}\""),
        _ => raw_block(lines, indent),
    }
}

fn exact(s: &str) -> String {
    if s.is_empty() {
        return String::new();
    }
    if s.contains('\r') {
        return format!("{s:?}");
    }
    let h = hashes(s);
    format!("r{h}\"{s}\"{h}")
}

fn raw_block(lines: &[&str], indent: &str) -> String {
    let h = hashes(&lines.join("\n"));
    let mut out = format!("r{h}\"\n");
    for l in lines {
        if !l.is_empty() {
            out.push_str(indent);
            out.push_str("    ");
            out.push_str(&l.replace('\r', ""));
        }
        out.push('\n');
    }
    out.push_str(indent);
    out.push_str("    \"");
    out.push_str(&h);
    out
}

fn hashes(s: &str) -> String {
    let mut h = String::new();
    while s.contains(&format!("\"{h}")) {
        h.push('#');
    }
    h
}
