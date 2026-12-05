use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tok {
    Ident,
    Punct(u8),
    Str,
    Other,
}

#[derive(Clone, Copy, Debug)]
struct Token {
    kind: Tok,
    start: usize,
    end: usize,
}

#[derive(Debug)]
pub(crate) struct Source<'a> {
    src: &'a str,
    toks: Vec<Token>,
    lines: Vec<usize>,
}

#[derive(Debug)]
pub(crate) struct Literal<'a> {
    pub(crate) name: &'a str,
    pub(crate) inner: Range<usize>,
    pub(crate) value: String,
    pub(crate) indent: &'a str,
    pub(crate) col: usize,
}

#[derive(Debug)]
pub(crate) struct Tail<'a> {
    pub(crate) at: usize,
    pub(crate) semicolon: Option<usize>,
    pub(crate) indent: &'a str,
    pub(crate) own_line: bool,
}

impl<'a> Source<'a> {
    pub(crate) fn new(src: &'a str) -> Source<'a> {
        let lines = std::iter::once(0)
            .chain(src.match_indices('\n').map(|(i, _)| i + 1))
            .collect();
        Source {
            src,
            toks: tokenize(src.as_bytes()),
            lines,
        }
    }

    fn text(&self, t: Token) -> &'a str {
        &self.src[t.start..t.end]
    }

    fn is(&self, k: usize, kind: Tok) -> bool {
        self.toks.get(k).is_some_and(|t| t.kind == kind)
    }

    fn offset(&self, line: u32, col: u32) -> Option<usize> {
        let start = *self
            .lines
            .get(usize::try_from(line).ok()?.checked_sub(1)?)?;
        let col = usize::try_from(col).ok()?.checked_sub(1)?;
        self.src[start..]
            .char_indices()
            .nth(col)
            .map(|(o, _)| start + o)
    }

    fn line_col(&self, off: usize) -> (u32, u32) {
        let line = self.lines.partition_point(|&s| s <= off);
        let col = self.src[self.lines[line - 1]..off].chars().count() + 1;
        (
            u32::try_from(line).unwrap_or(u32::MAX),
            u32::try_from(col).unwrap_or(u32::MAX),
        )
    }

    fn line_start(&self, off: usize) -> usize {
        self.lines[self.lines.partition_point(|&s| s <= off) - 1]
    }

    fn indent(&self, off: usize) -> &'a str {
        let rest = &self.src[self.line_start(off)..];
        &rest[..rest.len() - rest.trim_start_matches([' ', '\t']).len()]
    }

    pub(crate) fn literal_at(&self, line: u32, col: u32) -> Option<Literal<'a>> {
        let off = self.offset(line, col)?;
        let mut k = self.toks.iter().position(|t| t.start == off)?;
        let name = loop {
            if !self.is(k, Tok::Ident) {
                return None;
            }
            if self.is(k + 1, Tok::Punct(b':'))
                && self.is(k + 2, Tok::Punct(b':'))
                && self.is(k + 3, Tok::Ident)
            {
                k += 3;
                continue;
            }
            break self.text(self.toks[k]);
        };
        if !self.is(k + 1, Tok::Punct(b'!')) {
            return None;
        }
        let open = self.toks.get(k + 2)?;
        let close = match open.kind {
            Tok::Punct(b'(') => b')',
            Tok::Punct(b'[') => b']',
            Tok::Punct(b'{') => b'}',
            _ => return None,
        };
        let mut k = k + 3;
        let mut value = String::new();
        if self.is(k, Tok::Str) {
            value = decode(self.text(self.toks[k]))?;
            k += 1;
            if self.is(k, Tok::Punct(b',')) {
                k += 1;
            }
        }
        if !self.is(k, Tok::Punct(close)) {
            return None;
        }
        Some(Literal {
            name,
            inner: open.end..self.toks[k].start,
            value,
            indent: self.indent(off),
            col: self.src[self.line_start(off)..open.end].chars().count(),
        })
    }

    pub(crate) fn sites(&self) -> Vec<(u32, u32, &'a str)> {
        let mut out = Vec::new();
        for (k, t) in self.toks.iter().enumerate() {
            if t.kind != Tok::Ident
                || !matches!(self.text(*t), "expect" | "expect_exact")
                || !self.is(k + 1, Tok::Punct(b'!'))
                || !matches!(
                    self.toks.get(k + 2).map(|t| t.kind),
                    Some(Tok::Punct(b'(' | b'[' | b'{'))
                )
            {
                continue;
            }
            let mut s = k;
            while s >= 3
                && self.is(s - 1, Tok::Punct(b':'))
                && self.is(s - 2, Tok::Punct(b':'))
                && self.is(s - 3, Tok::Ident)
            {
                s -= 3;
            }
            let (line, col) = self.line_col(self.toks[s].start);
            out.push((line, col, self.text(self.toks[s])));
        }
        out
    }

    pub(crate) fn fn_tail(&self, name: &str) -> Option<Tail<'a>> {
        let k = (0..self.toks.len()).find(|&k| {
            self.is(k, Tok::Ident)
                && self.text(self.toks[k]) == "fn"
                && self.is(k + 1, Tok::Ident)
                && self.text(self.toks[k + 1]) == name
        })?;
        let mut depth = 0i32;
        let mut body = None;
        for j in k + 2..self.toks.len() {
            match self.toks[j].kind {
                Tok::Punct(b'(' | b'[') => depth += 1,
                Tok::Punct(b')' | b']') => depth -= 1,
                Tok::Punct(b'{') if depth == 0 => {
                    body = Some(j);
                    break;
                }
                Tok::Punct(b';') if depth == 0 => return None,
                _ => {}
            }
        }
        let body = body?;
        let mut depth = 0i32;
        let close = (body..self.toks.len()).find(|&j| {
            match self.toks[j].kind {
                Tok::Punct(b'{') => depth += 1,
                Tok::Punct(b'}') => depth -= 1,
                _ => {}
            }
            depth == 0
        })?;
        let last = self.toks[close - 1];
        let semicolon = match last.kind {
            Tok::Punct(b';' | b'{' | b'}') => None,
            _ => Some(last.end),
        };
        let at = self.toks[close].start;
        let line_start = self.line_start(at);
        let own_line = self.src[line_start..at].trim().is_empty();
        Some(Tail {
            at: if own_line { line_start } else { at },
            semicolon,
            indent: self.indent(at),
            own_line,
        })
    }
}

pub(crate) fn value(text: &str) -> Option<String> {
    match tokenize(text.as_bytes())[..] {
        [] => Some(String::new()),
        [t] if t.kind == Tok::Str => decode(&text[t.start..t.end]),
        _ => None,
    }
}

fn decode(text: &str) -> Option<String> {
    if let Some(rest) = text.strip_prefix('r') {
        let n = rest.bytes().take_while(|&b| b == b'#').count();
        let close = format!("\"{}", "#".repeat(n));
        return rest[n..]
            .strip_prefix('"')?
            .strip_suffix(close.as_str())
            .map(str::to_owned);
    }
    let inner = text.strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::with_capacity(inner.len());
    let mut it = inner.chars().peekable();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next()? {
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            't' => out.push('\t'),
            '0' => out.push('\0'),
            c @ ('\\' | '\'' | '"') => out.push(c),
            'x' => {
                let hex: String = it.by_ref().take(2).collect();
                out.push(char::from(
                    u8::from_str_radix(&hex, 16).ok().filter(|&b| b < 0x80)?,
                ));
            }
            'u' => {
                if it.next()? != '{' {
                    return None;
                }
                let hex: String = it.by_ref().take_while(|&c| c != '}').collect();
                out.push(char::from_u32(
                    u32::from_str_radix(&hex.replace('_', ""), 16).ok()?,
                )?);
            }
            '\n' | '\r' => {
                while it
                    .next_if(|c| matches!(c, ' ' | '\t' | '\n' | '\r'))
                    .is_some()
                {}
            }
            _ => return None,
        }
    }
    Some(out)
}

fn is_ident(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b >= 0x80
}

fn tokenize(s: &[u8]) -> Vec<Token> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        if c.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if c == b'/' && s.get(i + 1) == Some(&b'/') {
            while i < s.len() && s[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if c == b'/' && s.get(i + 1) == Some(&b'*') {
            i = block_comment(s, i);
            continue;
        }
        let start = i;
        let kind = if let Some(end) = string(s, i) {
            i = end;
            Tok::Str
        } else if c == b'\'' {
            i = quote(s, i);
            Tok::Other
        } else if is_ident(c) {
            while i < s.len() && is_ident(s[i]) {
                i += 1;
            }
            Tok::Ident
        } else {
            i += 1;
            Tok::Punct(c)
        };
        out.push(Token {
            kind,
            start,
            end: i,
        });
    }
    out
}

fn block_comment(s: &[u8], mut i: usize) -> usize {
    let mut depth = 0;
    while i < s.len() {
        if s[i..].starts_with(b"/*") {
            depth += 1;
            i += 2;
        } else if s[i..].starts_with(b"*/") {
            depth -= 1;
            i += 2;
            if depth == 0 {
                return i;
            }
        } else {
            i += 1;
        }
    }
    s.len()
}

fn string(s: &[u8], i: usize) -> Option<usize> {
    let mut j = i;
    if matches!(s[j], b'b' | b'c') {
        j += 1;
    }
    if s.get(j) == Some(&b'r') {
        j += 1;
        let n = s[j..].iter().take_while(|&&b| b == b'#').count();
        j += n;
        if s.get(j) != Some(&b'"') {
            return None;
        }
        j += 1;
        while j < s.len() {
            if s[j] == b'"' && s[j + 1..].iter().take(n).filter(|&&b| b == b'#').count() == n {
                return Some(j + 1 + n);
            }
            j += 1;
        }
        return Some(s.len());
    }
    if s.get(j) != Some(&b'"') {
        return None;
    }
    j += 1;
    while j < s.len() {
        match s[j] {
            b'\\' => j += 2,
            b'"' => return Some(j + 1),
            _ => j += 1,
        }
    }
    Some(s.len())
}

fn quote(s: &[u8], i: usize) -> usize {
    if s.get(i + 1) == Some(&b'\\') {
        let mut j = i + 3;
        while j < s.len() && s[j] != b'\'' {
            j += 1;
        }
        return (j + 1).min(s.len());
    }
    let len = match s.get(i + 1) {
        Some(&b) if b >= 0xF0 => 4,
        Some(&b) if b >= 0xE0 => 3,
        Some(&b) if b >= 0xC0 => 2,
        _ => 1,
    };
    if s.get(i + 1 + len) == Some(&b'\'') {
        return i + 2 + len;
    }
    let mut j = i + 1;
    while j < s.len() && is_ident(s[j]) {
        j += 1;
    }
    j
}
