// Plain language server and checker, for editors.
//
//   plain check file.plain          show problems without running
//   plain check file.plain --json   the same, for tools
//   plain lsp                       a Language Server Protocol server on stdin/stdout
use crate::value::{from_json, to_json, Value};
use indexmap::IndexMap;
use std::collections::HashMap;
use std::io::{BufRead, Read, Write};
use std::path::{Path, PathBuf};

const KEYWORDS: &[&str] = &[
    "set", "to", "say", "if", "then", "otherwise", "end", "repeat", "times", "while", "until", "forever", "for", "each", "in",
    "from", "add", "subtract", "multiply", "divide", "increase", "decrease", "by", "remove", "insert", "into", "sort",
    "reverse", "shuffle", "make", "a", "list", "called", "with", "thing", "map", "give", "back", "stop", "skip", "ask",
    "and", "store", "it", "read", "file", "write", "append", "delete", "wait", "seconds", "use", "try", "fails", "fail",
    "remember", "as", "is", "not", "or", "greater", "less", "than", "at", "least", "most", "empty", "even", "odd",
    "nothing", "yes", "no", "contains", "starts", "ends", "between", "random", "number", "item", "of", "sprite",
    "window", "sized", "colored", "every", "frame", "second", "when", "key", "held", "pressed", "move", "left", "right",
    "up", "down", "forward", "turn", "keep", "inside", "play", "shake", "screen", "show", "message", "hide", "start",
    "game", "app", "draw", "text", "box", "circle", "line", "image", "background", "title", "heading", "button",
    "clicked", "field", "bound", "checkbox", "toggle", "slider", "dropdown", "row", "column", "card", "spacer",
    "divider", "theme", "dark", "light", "someone", "visits", "sends", "reply", "error", "status", "serve", "server",
    "port", "open", "database", "save", "table", "everything", "fall", "solid", "bouncy", "cube", "sphere", "plane",
    "cylinder", "pyramid", "model", "camera", "follow", "looking", "touches", "below", "above", "resume",
];

pub struct Problem {
    pub line: usize,
    pub msg: String,
}

pub fn check_source(src: &str, base: &Path) -> Vec<Problem> {
    let mut known = std::collections::HashSet::new();
    crate::packages::imported_names(base, src, 0, &mut known);
    match crate::parser::parse_program_with(src, &known) {
        Ok(_) => vec![],
        Err((line, msg)) => vec![Problem { line, msg }],
    }
}

pub fn check_cmd(file: &str, json: bool) -> i32 {
    let src = match std::fs::read_to_string(file) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("I couldn't open \"{}\": {}", file, e);
            return 1;
        }
    };
    let base = Path::new(file).parent().map(|p| p.to_path_buf()).filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| PathBuf::from("."));
    let probs = check_source(&src, &base);
    if json {
        let list: Vec<Value> = probs
            .iter()
            .map(|p| {
                let mut m = IndexMap::new();
                m.insert("line".to_string(), Value::Num(p.line as f64));
                m.insert("message".to_string(), Value::text(p.msg.clone()));
                Value::map(m)
            })
            .collect();
        println!("{}", to_json(&Value::list(list)));
    } else if probs.is_empty() {
        println!("No problems found in {}", file);
    } else {
        for p in &probs {
            println!("Line {}: {}", p.line, p.msg);
        }
    }
    if probs.is_empty() {
        0
    } else {
        1
    }
}

fn send(out: &mut impl Write, msg: &str) {
    let _ = write!(out, "Content-Length: {}\r\n\r\n{}", msg.len(), msg);
    let _ = out.flush();
}

fn s(v: &str) -> Value {
    Value::text(v)
}

fn obj(pairs: Vec<(&str, Value)>) -> Value {
    let mut m = IndexMap::new();
    for (k, v) in pairs {
        m.insert(k.to_string(), v);
    }
    Value::map(m)
}

fn uri_to_path(uri: &str) -> PathBuf {
    let p = uri.trim_start_matches("file://");
    let mut out = String::new();
    let b = p.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(x) = u8::from_str_radix(&p[i + 1..i + 3], 16) {
                out.push(x as char);
                i += 3;
                continue;
            }
        }
        out.push(b[i] as char);
        i += 1;
    }
    // file:///C:/x on Windows
    if out.len() > 2 && out.as_bytes()[0] == b'/' && out.as_bytes()[2] == b':' {
        out.remove(0);
    }
    PathBuf::from(out)
}

fn diagnostics(uri: &str, text: &str) -> Value {
    let path = uri_to_path(uri);
    let base = path.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from("."));
    let probs = check_source(text, &base);
    let diags: Vec<Value> = probs
        .iter()
        .map(|p| {
            let line = p.line.saturating_sub(1) as f64;
            let len = text.lines().nth(p.line.saturating_sub(1)).map(|l| l.len()).unwrap_or(1) as f64;
            obj(vec![
                (
                    "range",
                    obj(vec![
                        ("start", obj(vec![("line", Value::Num(line)), ("character", Value::Num(0.0))])),
                        ("end", obj(vec![("line", Value::Num(line)), ("character", Value::Num(len.max(1.0)))])),
                    ]),
                ),
                ("severity", Value::Num(1.0)),
                ("source", s("plain")),
                ("message", s(&p.msg)),
            ])
        })
        .collect();
    obj(vec![
        ("jsonrpc", s("2.0")),
        ("method", s("textDocument/publishDiagnostics")),
        ("params", obj(vec![("uri", s(uri)), ("diagnostics", Value::list(diags))])),
    ])
}

fn completions(text: &str) -> Value {
    let mut items: Vec<Value> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut push = |label: String, kind: f64, detail: &str| {
        if seen.insert(label.clone()) {
            items.push(obj(vec![("label", Value::text(label)), ("kind", Value::Num(kind)), ("detail", s(detail))]));
        }
    };
    for k in KEYWORDS {
        push(k.to_string(), 14.0, "Plain word");
    }
    for b in crate::parser::BUILTINS {
        push(b.to_string(), 3.0, "built-in");
    }
    for line in text.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        if words.len() >= 2 {
            let first = words[0].to_lowercase();
            if first == "to" {
                push(words[1].to_lowercase(), 3.0, "your command");
            }
            if first == "set" || first == "remember" {
                push(words[1].trim_end_matches("'s").to_lowercase(), 6.0, "your value");
            }
            if let Some(i) = words.iter().position(|w| *w == "called") {
                if let Some(n) = words.get(i + 1) {
                    push(n.to_lowercase(), 6.0, "your value");
                }
            }
        }
    }
    Value::list(items)
}

pub fn run_lsp() -> i32 {
    let stdin = std::io::stdin();
    let mut input = stdin.lock();
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    let mut docs: HashMap<String, String> = HashMap::new();
    loop {
        // read headers
        let mut len = 0usize;
        loop {
            let mut line = String::new();
            if input.read_line(&mut line).unwrap_or(0) == 0 {
                return 0;
            }
            let t = line.trim();
            if t.is_empty() {
                break;
            }
            if let Some(v) = t.strip_prefix("Content-Length:") {
                len = v.trim().parse().unwrap_or(0);
            }
        }
        let mut buf = vec![0u8; len];
        if input.read_exact(&mut buf).is_err() {
            return 0;
        }
        let Ok(msg) = from_json(&String::from_utf8_lossy(&buf)) else { continue };
        let method = msg.get("method").to_string();
        let id = msg.get("id");
        let params = msg.get("params");
        let reply = |result: Value| obj(vec![("jsonrpc", s("2.0")), ("id", id.clone()), ("result", result)]);
        match method.as_str() {
            "initialize" => {
                let caps = obj(vec![
                    ("textDocumentSync", Value::Num(1.0)),
                    ("completionProvider", obj(vec![("triggerCharacters", Value::list(vec![s(" ")]))])),
                    ("hoverProvider", Value::Bool(true)),
                ]);
                let result = obj(vec![("capabilities", caps), ("serverInfo", obj(vec![("name", s("plain")), ("version", s(env!("CARGO_PKG_VERSION")))]))]);
                send(&mut out, &to_json(&reply(result)));
            }
            "shutdown" => send(&mut out, &to_json(&reply(Value::Nothing))),
            "exit" => return 0,
            "textDocument/didOpen" => {
                let doc = params.get("textDocument");
                let uri = doc.get("uri").to_string();
                let text = doc.get("text").to_string();
                send(&mut out, &to_json(&diagnostics(&uri, &text)));
                docs.insert(uri, text);
            }
            "textDocument/didChange" => {
                let uri = params.get("textDocument").get("uri").to_string();
                if let Value::List(ch) = params.get("contentChanges") {
                    if let Some(last) = ch.borrow().last() {
                        let text = last.get("text").to_string();
                        send(&mut out, &to_json(&diagnostics(&uri, &text)));
                        docs.insert(uri, text);
                    }
                }
            }
            "textDocument/didClose" => {
                docs.remove(&params.get("textDocument").get("uri").to_string());
            }
            "textDocument/completion" => {
                let uri = params.get("textDocument").get("uri").to_string();
                let text = docs.get(&uri).cloned().unwrap_or_default();
                send(&mut out, &to_json(&reply(completions(&text))));
            }
            "textDocument/hover" => {
                let uri = params.get("textDocument").get("uri").to_string();
                let text = docs.get(&uri).cloned().unwrap_or_default();
                let line = params.get("position").getf("line") as usize;
                let ch = params.get("position").getf("character") as usize;
                let word = text
                    .lines()
                    .nth(line)
                    .map(|l| {
                        let c: Vec<char> = l.chars().collect();
                        let mut a = ch.min(c.len());
                        let mut b = a;
                        while a > 0 && (c[a - 1].is_alphanumeric() || c[a - 1] == '_') {
                            a -= 1;
                        }
                        while b < c.len() && (c[b].is_alphanumeric() || c[b] == '_') {
                            b += 1;
                        }
                        c[a..b].iter().collect::<String>().to_lowercase()
                    })
                    .unwrap_or_default();
                let info = hover_text(&word, &text);
                let res = match info {
                    Some(t) => obj(vec![("contents", obj(vec![("kind", s("markdown")), ("value", Value::text(t))]))]),
                    None => Value::Nothing,
                };
                send(&mut out, &to_json(&reply(res)));
            }
            _ => {
                if !matches!(id, Value::Nothing) {
                    send(&mut out, &to_json(&reply(Value::Nothing)));
                }
            }
        }
    }
}

fn hover_text(word: &str, text: &str) -> Option<String> {
    for l in text.lines() {
        let t = l.trim();
        let low = t.to_lowercase();
        if low.starts_with(&format!("to {} ", word)) || low == format!("to {}", word) {
            return Some(format!("Your command:\n```\n{}\n```", t));
        }
    }
    let doc = match word {
        "set" => "**set** name **to** value  \nStores a value. `set score to 0`",
        "say" => "**say** value  \nShows text. `say \"Hello, {name}\"`",
        "repeat" => "**repeat** n **times** ... **end**  \nAlso `repeat while`, `repeat until`, `repeat forever`.",
        "remember" => "**remember** name **as** value  \nSets a value only if it doesn't exist yet. Use it for app and game state.",
        "every" => "**every frame** ... **end** runs about 60 times a second.  \n**every 2 seconds** ... **end** runs on a timer.",
        "fetch" => "**fetch** url  \nGets data from the web. JSON comes back as lists and things.",
        "reply" => "**reply with** value  \nAnswers a web request. Things and lists are sent as JSON.",
        "make" => "**make a list / thing / sprite / window / cube / sphere / plane called** name ...",
        "touches" => "a **touches** b  \nYes when two sprites or 3D objects overlap.",
        "use" => "**use** game / ui / web / database / 3d, or **use** \"file.plain\" or \"owner/package\"",
        _ => return None,
    };
    Some(doc.to_string())
}
