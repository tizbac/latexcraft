//! A small regular-expression matcher for the advanced Find & Replace dialog.
//!
//! It supports literals, `.`, character classes (`[a-z]`, `[^0-9]`), the usual escapes
//! (`\d`, `\w`, `\s`, `\D`, `\W`, `\S`, `\n`, `\t`), anchors (`^`, `$`), alternation (`|`),
//! and the quantifiers `*`, `+`, `?`. Matching is case-insensitive when requested and
//! always returns byte offsets into the original UTF-8 string.

#[derive(Clone, Debug)]
enum Kind {
    Lit(char),
    Any,
    Class {
        negated: bool,
        items: Vec<ClassItem>,
    },
    WordBoundary,
    Start,
    End,
}

#[derive(Clone, Debug)]
enum ClassItem {
    Char(char),
    Range(char, char),
    Digit(bool),
    Word(bool),
    Space(bool),
}

#[derive(Clone, Debug)]
struct Atom {
    kind: Kind,
    min: usize,
    max: usize,
}

fn class_matches(items: &[ClassItem], c: char) -> bool {
    items.iter().any(|item| match item {
        ClassItem::Char(x) => *x == c,
        ClassItem::Range(a, b) => c >= *a && c <= *b,
        ClassItem::Digit(pos) => c.is_ascii_digit() == *pos,
        ClassItem::Word(pos) => (c.is_alphanumeric() || c == '_') == *pos,
        ClassItem::Space(pos) => c.is_whitespace() == *pos,
    })
}

fn atom_matches(atom: &Atom, chars: &[char], idx: usize, case_insensitive: bool) -> bool {
    match &atom.kind {
        Kind::Start => idx == 0,
        Kind::End => idx == chars.len(),
        Kind::WordBoundary => {
            let before = idx.checked_sub(1).and_then(|i| chars.get(i)).copied();
            let after = chars.get(idx).copied();
            let is_word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
            is_word(before) != is_word(after)
        }
        _ => {
            let Some(&c) = chars.get(idx) else {
                return false;
            };
            let eq = |a: char, b: char| {
                if case_insensitive {
                    a.to_lowercase().eq(b.to_lowercase())
                } else {
                    a == b
                }
            };
            match &atom.kind {
                Kind::Lit(x) => eq(*x, c),
                Kind::Any => c != '\n',
                Kind::Class { negated, items } => {
                    let hit = if case_insensitive {
                        class_matches(items, c)
                            || class_matches(items, c.to_ascii_lowercase())
                            || class_matches(items, c.to_ascii_uppercase())
                    } else {
                        class_matches(items, c)
                    };
                    hit != *negated
                }
                _ => false,
            }
        }
    }
}

fn parse_branch(pattern: &str) -> Vec<Atom> {
    let mut atoms: Vec<Atom> = Vec::new();
    let chars: Vec<char> = pattern.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        let (kind, consumed) = match chars[i] {
            '.' => (Some(Kind::Any), 1),
            '^' => (Some(Kind::Start), 1),
            '$' => (Some(Kind::End), 1),
            '\\' if i + 1 < chars.len() => {
                let c = chars[i + 1];
                let kind = match c {
                    'd' => Kind::Class {
                        negated: false,
                        items: vec![ClassItem::Digit(true)],
                    },
                    'D' => Kind::Class {
                        negated: false,
                        items: vec![ClassItem::Digit(false)],
                    },
                    'w' => Kind::Class {
                        negated: false,
                        items: vec![ClassItem::Word(true)],
                    },
                    'W' => Kind::Class {
                        negated: false,
                        items: vec![ClassItem::Word(false)],
                    },
                    's' => Kind::Class {
                        negated: false,
                        items: vec![ClassItem::Space(true)],
                    },
                    'S' => Kind::Class {
                        negated: false,
                        items: vec![ClassItem::Space(false)],
                    },
                    'b' => Kind::WordBoundary,
                    'n' => Kind::Lit('\n'),
                    't' => Kind::Lit('\t'),
                    other => Kind::Lit(other),
                };
                (Some(kind), 2)
            }
            '[' => {
                let mut j = i + 1;
                let mut negated = false;
                if j < chars.len() && chars[j] == '^' {
                    negated = true;
                    j += 1;
                }
                let mut items = Vec::new();
                let mut first = true;
                while j < chars.len() && (chars[j] != ']' || first) {
                    first = false;
                    let c = if chars[j] == '\\' && j + 1 < chars.len() {
                        let esc = chars[j + 1];
                        j += 2;
                        match esc {
                            'd' => {
                                items.push(ClassItem::Digit(true));
                                continue;
                            }
                            'w' => {
                                items.push(ClassItem::Word(true));
                                continue;
                            }
                            's' => {
                                items.push(ClassItem::Space(true));
                                continue;
                            }
                            'n' => '\n',
                            't' => '\t',
                            other => other,
                        }
                    } else {
                        let c = chars[j];
                        j += 1;
                        c
                    };
                    if j + 1 < chars.len() && chars[j] == '-' && chars[j + 1] != ']' {
                        let end = chars[j + 1];
                        items.push(ClassItem::Range(c, end));
                        j += 2;
                    } else {
                        items.push(ClassItem::Char(c));
                    }
                }
                if j < chars.len() && chars[j] == ']' {
                    j += 1;
                }
                (Some(Kind::Class { negated, items }), j - i)
            }
            '(' | ')' => (None, 1),
            c => (Some(Kind::Lit(c)), 1),
        };
        i += consumed;
        let Some(kind) = kind else { continue };
        let mut min = 1usize;
        let mut max = 1usize;
        if i < chars.len() {
            match chars[i] {
                '*' => {
                    min = 0;
                    max = usize::MAX;
                    i += 1;
                }
                '+' => {
                    min = 1;
                    max = usize::MAX;
                    i += 1;
                }
                '?' => {
                    min = 0;
                    max = 1;
                    i += 1;
                }
                _ => {}
            }
        }
        atoms.push(Atom { kind, min, max });
    }
    atoms
}

fn split_branches(pattern: &str) -> Vec<Vec<Atom>> {
    let mut branches = Vec::new();
    let mut current = String::new();
    let chars: Vec<char> = pattern.chars().collect();
    let mut i = 0usize;
    let mut in_class = false;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' && i + 1 < chars.len() {
            current.push(c);
            current.push(chars[i + 1]);
            i += 2;
            continue;
        }
        if c == '[' {
            in_class = true;
        } else if c == ']' {
            in_class = false;
        }
        if c == '|' && !in_class {
            branches.push(parse_branch(&current));
            current.clear();
        } else {
            current.push(c);
        }
        i += 1;
    }
    branches.push(parse_branch(&current));
    branches
}

fn match_at(
    atoms: &[Atom],
    atom_idx: usize,
    chars: &[char],
    pos: usize,
    case_insensitive: bool,
) -> Option<usize> {
    if atom_idx >= atoms.len() {
        return Some(pos);
    }
    let atom = &atoms[atom_idx];
    if !atom_matches(atom, chars, pos, case_insensitive) {
        // Zero-width anchors and zero-length quantifiers.
        if atom.min == 0 {
            return match_at(atoms, atom_idx + 1, chars, pos, case_insensitive);
        }
        return None;
    }
    // Collect as many repetitions as possible (bounded), then backtrack greedily.
    let mut positions = vec![pos];
    let mut cur = pos;
    while positions.len() - 1 < atom.max {
        if atom_matches(atom, chars, cur, case_insensitive) {
            if matches!(atom.kind, Kind::Start | Kind::End | Kind::WordBoundary) {
                break;
            }
            cur += 1;
            positions.push(cur);
        } else {
            break;
        }
    }
    for count in (atom.min..=positions.len() - 1).rev() {
        let next_pos = positions[count];
        if let Some(end) = match_at(atoms, atom_idx + 1, chars, next_pos, case_insensitive) {
            return Some(end);
        }
    }
    None
}

/// Find all non-overlapping matches, returned as byte ranges.
pub fn find_all(text: &str, pattern: &str, case_sensitive: bool) -> Vec<(usize, usize)> {
    if pattern.is_empty() {
        return Vec::new();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut offsets = Vec::with_capacity(chars.len() + 1);
    let mut byte = 0usize;
    for c in &chars {
        offsets.push(byte);
        byte += c.len_utf8();
    }
    offsets.push(byte);
    let branches = split_branches(pattern);
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos <= chars.len() {
        let mut best: Option<usize> = None;
        for atoms in &branches {
            if let Some(end) = match_at(atoms, 0, &chars, pos, !case_sensitive) {
                if end > pos && best.map_or(true, |b| end > b) {
                    best = Some(end);
                }
            }
        }
        if let Some(end) = best {
            out.push((offsets[pos], offsets[end]));
            pos = end;
        } else {
            pos += 1;
        }
    }
    out
}

/// Replace all matches in `text`; `$0` in `replacement` is replaced with the match text.
pub fn replace_all(text: &str, pattern: &str, replacement: &str, case_sensitive: bool) -> String {
    let matches = find_all(text, pattern, case_sensitive);
    if matches.is_empty() {
        return text.to_string();
    }
    let mut out = String::new();
    let mut last = 0usize;
    for (start, end) in matches {
        if start < last || end > text.len() {
            continue;
        }
        out.push_str(&text[last..start]);
        let matched = &text[start..end];
        out.push_str(&replacement.replace("$0", matched));
        last = end;
    }
    out.push_str(&text[last..]);
    out
}
