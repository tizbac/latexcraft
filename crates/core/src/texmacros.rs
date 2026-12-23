//! Simple LaTeX macro collection and expansion used when importing `.tex` files.

#[derive(Clone)]
struct TexMacro {
    name: String,
    args: usize,
    default: Option<String>,
    body: String,
}

fn read_group(src: &str, start: usize, open: char, close: char) -> Option<(String, usize)> {
    if src[start..].chars().next() != Some(open) {
        return None;
    }
    let mut depth = 0usize;
    let mut end = None;
    for (idx, ch) in src[start..].char_indices() {
        if ch == open {
            depth += 1;
        } else if ch == close {
            depth -= 1;
            if depth == 0 {
                end = Some(start + idx + ch.len_utf8());
                break;
            }
        }
    }
    let end = end?;
    let inner_start = start + open.len_utf8();
    let inner_end = end - close.len_utf8();
    Some((src[inner_start..inner_end].to_string(), end))
}

fn skip_ws(s: &str, mut i: usize) -> usize {
    while i < s.len() {
        match s[i..].chars().next() {
            Some(c) if c.is_whitespace() => i += c.len_utf8(),
            _ => break,
        }
    }
    i
}

fn read_macro_arg(s: &str, i: usize) -> Option<(String, usize)> {
    let i = skip_ws(s, i);
    if i >= s.len() {
        return None;
    }
    if let Some((inner, end)) = read_group(s, i, '{', '}') {
        return Some((inner, end));
    }
    let c = s[i..].chars().next()?;
    if c == '\\' {
        let rest = &s[i + 1..];
        let len = rest
            .chars()
            .take_while(|ch| ch.is_alphabetic())
            .map(char::len_utf8)
            .sum::<usize>();
        let end = if len > 0 {
            i + 1 + len
        } else {
            i + 1 + rest.chars().next().map(char::len_utf8).unwrap_or(0)
        };
        return Some((s[i..end].to_string(), end));
    }
    Some((c.to_string(), i + c.len_utf8()))
}

fn command_end(s: &str, start: usize) -> usize {
    // `start` points at the backslash.
    let rest = &s[start + 1..];
    rest.char_indices()
        .find(|(_, c)| !c.is_alphabetic())
        .map(|(idx, _)| start + 1 + idx)
        .unwrap_or(s.len())
}

/// Expand simple user macros (`\newcommand`, `\renewcommand`, `\providecommand`, `\def`
/// and `\DeclareMathOperator`) in a LaTeX source string before importing it.
pub fn expand_tex_macros(source: &str) -> String {
    let mut macros: Vec<TexMacro> = Vec::new();
    let mut work = source.to_string();
    for pat in ["\\newcommand", "\\renewcommand", "\\providecommand"] {
        let mut search = 0usize;
        while let Some(rel) = work[search..].find(pat) {
            let start = search + rel;
            if work[..start].ends_with('\\') {
                search = start + pat.len();
                continue;
            }
            let mut i = skip_ws(&work, start + pat.len());
            let name = if let Some((group, end)) = read_group(&work, i, '{', '}') {
                let g = group.trim().to_string();
                i = end;
                g.trim_start_matches('\\').to_string()
            } else if work[i..].starts_with('\\') {
                let end = command_end(&work, i);
                let name = work[i + 1..end].to_string();
                i = end;
                name
            } else {
                search = start + pat.len();
                continue;
            };
            i = skip_ws(&work, i);
            let mut args = 0usize;
            if work[i..].starts_with('[')
                && let Some((n, end)) = read_group(&work, i, '[', ']')
            {
                args = n.trim().parse::<usize>().unwrap_or(0);
                i = end;
            }
            i = skip_ws(&work, i);
            let mut default = None;
            if work[i..].starts_with('[')
                && let Some((d, end)) = read_group(&work, i, '[', ']')
            {
                default = Some(d);
                i = end;
            }
            i = skip_ws(&work, i);
            if let Some((body, end)) = read_group(&work, i, '{', '}') {
                if !name.is_empty() {
                    macros.push(TexMacro {
                        name,
                        args,
                        default,
                        body,
                    });
                }
                work.replace_range(start..end, "");
                search = start;
            } else {
                search = start + pat.len();
            }
        }
    }
    // \def\name#1#2{body}
    let mut search = 0usize;
    while let Some(rel) = work[search..].find("\\def") {
        let start = search + rel;
        if work[..start].ends_with('\\') {
            search = start + 4;
            continue;
        }
        let mut i = start + 4;
        if !work[i..].starts_with('\\') {
            search = start + 4;
            continue;
        }
        let end_name = command_end(&work, i);
        let name = work[i + 1..end_name].to_string();
        i = end_name;
        let mut args = 0usize;
        loop {
            let j = skip_ws(&work, i);
            if work[j..].starts_with('#') {
                let mut k = j + 1;
                while k < work.len() && work.as_bytes()[k].is_ascii_digit() {
                    k += 1;
                }
                if k > j + 1 {
                    args = args.max(work[j + 1..k].parse::<usize>().unwrap_or(args));
                    i = k;
                    continue;
                }
            }
            break;
        }
        i = skip_ws(&work, i);
        if let Some((body, end)) = read_group(&work, i, '{', '}') {
            macros.push(TexMacro {
                name,
                args,
                default: None,
                body,
            });
            work.replace_range(start..end, "");
            search = start;
        } else {
            search = start + 4;
        }
    }
    // \DeclareMathOperator{\name}{body}
    let mut search = 0usize;
    while let Some(rel) = work[search..].find("\\DeclareMathOperator") {
        let start = search + rel;
        if work[..start].ends_with('\\') {
            search = start + 21;
            continue;
        }
        let mut i = skip_ws(&work, start + "\\DeclareMathOperator".len());
        if work[i..].starts_with('*') {
            i += 1;
        }
        i = skip_ws(&work, i);
        if let Some((name, mid)) = read_group(&work, i, '{', '}')
            && let Some((body, end)) = read_group(&work, skip_ws(&work, mid), '{', '}')
        {
            macros.push(TexMacro {
                name: name.trim().trim_start_matches('\\').to_string(),
                args: 0,
                default: None,
                body: format!("\\operatorname{{{body}}}"),
            });
            work.replace_range(start..end, "");
            search = start;
            continue;
        }
        search = start + 21;
    }
    if macros.is_empty() {
        return work;
    }
    for _pass in 0..8 {
        let mut changed = false;
        for m in &macros {
            let needle = format!("\\{}", m.name);
            let mut search = 0usize;
            let mut out = String::with_capacity(work.len());
            while let Some(rel) = work[search..].find(&needle) {
                let start = search + rel;
                let after = start + needle.len();
                let boundary = work[after..]
                    .chars()
                    .next()
                    .map(|c| !c.is_alphabetic())
                    .unwrap_or(true);
                let escaped = work[..start]
                    .chars()
                    .rev()
                    .take_while(|c| *c == '\\')
                    .count()
                    % 2
                    == 1;
                if !boundary || escaped {
                    out.push_str(&work[search..after]);
                    search = after;
                    continue;
                }
                let mut pos = after;
                let mut args: Vec<String> = Vec::new();
                if m.default.is_some() {
                    let j = skip_ws(&work, pos);
                    if work[j..].starts_with('[')
                        && let Some((opt, end)) = read_group(&work, j, '[', ']')
                    {
                        args.push(opt);
                        pos = end;
                    } else {
                        args.push(m.default.clone().unwrap_or_default());
                    }
                }
                let required = m
                    .args
                    .saturating_sub(m.default.as_ref().map(|_| 1).unwrap_or(0));
                let already = args.len();
                let mut ok = true;
                for _ in 0..required.saturating_sub(already) {
                    match read_macro_arg(&work, pos) {
                        Some((a, end)) => {
                            args.push(a);
                            pos = end;
                        }
                        None => {
                            ok = false;
                            break;
                        }
                    }
                }
                if !ok {
                    out.push_str(&work[search..after]);
                    search = after;
                    continue;
                }
                let mut body = m.body.clone();
                for (idx, arg) in args.iter().enumerate().rev() {
                    body = body.replace(&format!("#{}", idx + 1), arg);
                }
                out.push_str(&work[search..start]);
                out.push_str(&body);
                search = pos;
                changed = true;
            }
            out.push_str(&work[search..]);
            work = out;
        }
        if !changed {
            break;
        }
    }
    work
}
