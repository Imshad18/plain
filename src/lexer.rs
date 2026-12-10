// Plain lexer: turns source text into tokens.

#[derive(Debug, Clone, PartialEq)]
pub enum T {
    Word(String),
    Num(f64),
    Str(String),
    Sym(String),
    Possessive,
    Newline,
    Eof,
}

#[derive(Debug, Clone)]
pub struct Token {
    pub t: T,
    pub line: usize,
}

pub fn lex(src: &str) -> Result<Vec<Token>, (usize, String)> {
    let chars: Vec<char> = src.chars().collect();
    let mut i = 0;
    let mut line = 1;
    let mut out: Vec<Token> = Vec::new();
    let mut depth = 0i32; // inside () [] {} newlines are ignored

    let push = |out: &mut Vec<Token>, t: T, line: usize| {
        if t == T::Newline {
            if matches!(out.last(), None | Some(Token { t: T::Newline, .. })) {
                return;
            }
        }
        out.push(Token { t, line });
    };

    while i < chars.len() {
        let c = chars[i];
        if c == '\n' {
            if depth <= 0 {
                push(&mut out, T::Newline, line);
            }
            line += 1;
            i += 1;
            continue;
        }
        if c == ';' {
            push(&mut out, T::Newline, line);
            i += 1;
            continue;
        }
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '#' {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        // possessive 's
        if (c == '\'' || c == '\u{2019}') && i + 1 < chars.len() && (chars[i + 1] == 's' || chars[i + 1] == 'S')
            && (i + 2 >= chars.len() || !chars[i + 2].is_alphanumeric())
        {
            push(&mut out, T::Possessive, line);
            i += 2;
            continue;
        }
        if c == '"' || c == '\u{201C}' {
            let start_line = line;
            i += 1;
            let mut s = String::new();
            loop {
                if i >= chars.len() {
                    return Err((start_line, "This text is missing its closing quote \"".into()));
                }
                let ch = chars[i];
                if ch == '"' || ch == '\u{201D}' {
                    i += 1;
                    break;
                }
                if ch == '\\' && i + 1 < chars.len() {
                    let n = chars[i + 1];
                    match n {
                        'n' => s.push('\n'),
                        't' => s.push('\t'),
                        '"' => s.push('"'),
                        '\\' => s.push('\\'),
                        '{' => s.push_str("{{"),
                        '}' => s.push_str("}}"),
                        other => {
                            s.push('\\');
                            s.push(other)
                        }
                    }
                    i += 2;
                    continue;
                }
                if ch == '\n' {
                    line += 1;
                }
                s.push(ch);
                i += 1;
            }
            push(&mut out, T::Str(s), start_line);
            continue;
        }
        if c.is_ascii_digit() || (c == '.' && i + 1 < chars.len() && chars[i + 1].is_ascii_digit()) {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '_') {
                i += 1;
            }
            if i + 1 < chars.len() && chars[i] == '.' && chars[i + 1].is_ascii_digit() {
                i += 1;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    i += 1;
                }
            }
            if i < chars.len() && chars[i].is_alphabetic() {
                // words like 3d and 2d
                while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                    i += 1;
                }
                let w: String = chars[start..i].iter().collect::<String>().to_lowercase();
                push(&mut out, T::Word(w), line);
                continue;
            }
            let text: String = chars[start..i].iter().filter(|c| **c != '_').collect();
            let n: f64 = text.parse().map_err(|_| (line, format!("'{}' is not a valid number", text)))?;
            push(&mut out, T::Num(n), line);
            continue;
        }
        if c.is_alphabetic() || c == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let w: String = chars[start..i].iter().collect::<String>().to_lowercase();
            if w == "the" {
                continue; // filler word
            }
            push(&mut out, T::Word(w), line);
            continue;
        }
        let two: String = chars[i..(i + 2).min(chars.len())].iter().collect();
        if ["<=", ">=", "==", "!=", "=>"].contains(&two.as_str()) {
            push(&mut out, T::Sym(two), line);
            i += 2;
            continue;
        }
        if "+-*/%()[]{},:.<>=".contains(c) {
            match c {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth -= 1,
                _ => {}
            }
            push(&mut out, T::Sym(c.to_string()), line);
            i += 1;
            continue;
        }
        return Err((line, format!("I don't understand the character '{}'", c)));
    }
    push(&mut out, T::Newline, line);
    out.push(Token { t: T::Eof, line });
    Ok(out)
}
