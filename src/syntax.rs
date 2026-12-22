use super::*;
use std::{cell::RefCell, collections::VecDeque};
use syntect::{
    easy::HighlightLines,
    highlighting::{Color, StyleModifier, Theme, ThemeItem},
    parsing::{SyntaxReference, SyntaxSet},
};
static SET: LazyLock<SyntaxSet> = LazyLock::new(two_face::syntax::extra_newlines);

pub fn detect(name: &str, text: &str) -> &'static SyntaxReference {
    let mut suffix = name;
    loop {
        let key = match suffix {
            "C" => "cpp",
            "jsonc" | "geojson" | "jsonl" => "json",
            "mdx" => "md",
            "pyi" | "pyw" => "py",
            "mts" | "cts" => "ts",
            "Dockerfile" | "Containerfile" => "Dockerfile",
            _ => suffix,
        };
        if let Some(s) = SET.find_syntax_by_extension(key) {
            return s;
        }
        if suffix.starts_with("Dockerfile.") {
            return SET.find_syntax_by_name("Dockerfile").unwrap();
        }
        let Some((_, next)) = suffix.split_once('.') else {
            break;
        };
        suffix = next;
    }
    if text.starts_with("#!") {
        let prefix = &text[..text.floor_char_boundary(512)];
        if let Some(s) = SET.find_syntax_by_first_line(prefix.lines().next().unwrap_or_default()) {
            return s;
        }
    }
    SET.find_syntax_plain_text()
}

fn rgb(c: Color32) -> Color {
    Color {
        r: c.r(),
        g: c.g(),
        b: c.b(),
        a: 255,
    }
}
type Runs = Vec<(usize, Color32)>;
fn highlight(s: &SyntaxReference, text: &str, p: Palette) -> Runs {
    let plain = || vec![(text.len(), p.fg)];
    if s.name == "Plain Text" || text.len() > 512 * 1024 || text.lines().any(|l| l.len() > 16384) {
        return plain();
    }
    let mut theme = Theme::default();
    theme.settings.foreground = Some(rgb(p.fg));
    for (scope, c) in [
        ("comment, punctuation.definition.comment", p.muted),
        ("string, markup.inserted, markup.inline.raw", p.string),
        ("constant, variable.language, markup.deleted", p.number),
        ("keyword, storage, entity.name.tag, markup.bold", p.keyword),
        (
            "support, entity.name.function, variable.function, meta.function-call, markup.heading, entity.other.attribute-name",
            p.function,
        ),
        (
            "entity.name.type, entity.name.class, support.type, support.class, variable.parameter",
            p.caret,
        ),
    ] {
        theme.scopes.push(ThemeItem {
            scope: scope.parse().unwrap(),
            style: StyleModifier {
                foreground: Some(rgb(c)),
                ..Default::default()
            },
        });
    }
    let mut parser = HighlightLines::new(s, &theme);
    let mut runs: Runs = vec![];
    let mut end = 0;
    for line in text.split_inclusive('\n') {
        let Ok(parts) = parser.highlight_line(line, &SET) else {
            return plain();
        };
        for (style, token) in parts {
            end += token.len();
            let c = style.foreground;
            let color = Color32::from_rgb(c.r, c.g, c.b);
            if let Some(last) = runs.last_mut()
                && last.1 == color
            {
                last.0 = end;
            } else {
                runs.push((end, color));
            }
        }
    }
    if end != text.len() {
        return plain();
    }
    runs
}
struct Entry {
    syntax: &'static str,
    text: String,
    palette: Palette,
    runs: Runs,
}
thread_local! {static CACHE:RefCell<VecDeque<Entry>>=const{RefCell::new(VecDeque::new())};}
pub fn paint(
    s: &'static SyntaxReference,
    text: &str,
    p: Palette,
    mut add: impl FnMut(&str, Color32),
) {
    if text.len() > 512 * 1024 || s.name == "Plain Text" {
        add(text, p.fg);
        return;
    }
    CACHE.with_borrow_mut(|cache| {
        let entry = if let Some(i) = cache
            .iter()
            .position(|e| e.syntax == s.name && e.palette == p && e.text == text)
        {
            cache.remove(i).unwrap()
        } else {
            Entry {
                syntax: &s.name,
                text: text.to_owned(),
                palette: p,
                runs: highlight(s, text, p),
            }
        };
        let mut start = 0;
        for &(end, c) in &entry.runs {
            add(&text[start..end], c);
            start = end;
        }
        cache.push_front(entry);
        cache.truncate(4);
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn detection() {
        for (name, expected) in [
            ("a.RS", "Rust"),
            ("main.c", "C"),
            ("a.cpp", "C++"),
            ("App.jsx", "JavaScript (Babel)"),
            ("app.tsx", "TypeScriptReact"),
            ("Dockerfile.dev", "Dockerfile"),
            ("Makefile", "Makefile"),
            ("Cargo.lock", "TOML"),
            ("a.ps1", "PowerShell"),
            ("unknown.xyz123", "Plain Text"),
        ] {
            assert_eq!(detect(name, "").name, expected);
        }
        assert_eq!(detect("script", "#!/usr/bin/env python3\n").name, "Python");
    }
    #[test]
    fn grammar_round_trip() {
        let p = Appearance::default().resolve(true);
        for (n, t) in [
            ("a.py", "def greet():\n    return '世界'"),
            ("a.rs", "/* 🦀\nnext */ fn main() {}"),
            ("a.tsx", "const x = <div>Hello</div>"),
            ("a.sql", "SELECT * FROM users;"),
            ("a.json", "{\"price\": 42}"),
            ("a.go", "package main\nfunc main() {}"),
            ("a.sh", "#!/bin/bash\necho \"hi\""),
            ("a.cpp", "int main() {return 0;}"),
        ] {
            let mut out = String::new();
            let mut colored = false;
            paint(detect(n, t), t, p, |part, c| {
                out.push_str(part);
                colored |= c != p.fg;
            });
            assert_eq!(out, t);
            assert!(colored, "{n}");
        }
    }
}
