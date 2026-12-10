// Plain parser: turns tokens into a syntax tree.
use crate::ast::*;
use crate::lexer::{lex, Token, T};
use std::collections::HashSet;
use std::rc::Rc;

pub const BUILTINS: &[&str] = &[
    "length", "count", "size", "first", "last", "sum", "max", "min", "maximum", "minimum", "average",
    "round", "floor", "ceiling", "sqrt", "abs", "uppercase", "lowercase", "trim", "text", "number",
    "keys", "values", "join", "split", "replace", "range", "sin", "cos", "tan", "atan2", "power",
    "type", "sorted", "reversed", "exists", "lines", "words", "characters", "contains", "distance",
    "touches", "random", "position", "slice", "repeat_text", "json", "from_json", "time", "date",
    "angle", "clamp", "fetch", "unique", "index", "squared", "cube", "log", "env", "now",
    "frame_time", "mouse_x", "mouse_y", "window_width", "window_height", "fps", "download", "post",
];

pub const COLORS: &[&str] = &[
    "white", "black", "red", "green", "blue", "yellow", "orange", "purple", "pink", "gray", "grey",
    "brown", "cyan", "magenta", "teal", "gold", "silver", "navy", "lime", "maroon", "violet", "sky",
    "transparent",
];

const RESERVED: &[&str] = &[
    "and", "or", "not", "is", "then", "end", "otherwise", "else", "to", "times", "by", "from", "into",
    "as", "with", "at", "sized", "colored", "per", "when", "of", "in", "called", "contains", "does",
    "plus", "minus", "divided", "mod", "touches", "starts", "ends", "bound",
];

pub struct Parser {
    toks: Vec<Token>,
    pos: usize,
    funcs: HashSet<String>,
    open: Vec<(usize, String)>,
}

type PResult<X> = Result<X, (usize, String)>;

const STATEMENT_WORDS: &[&str] = &[
    "set", "let", "var", "remember", "say", "print", "show", "if", "repeat", "while", "until", "forever", "for",
    "add", "subtract", "multiply", "divide", "increase", "decrease", "remove", "delete", "clear", "empty", "insert",
    "put", "sort", "reverse", "shuffle", "make", "create", "to", "define", "give", "return", "stop", "break", "skip",
    "continue", "next", "quit", "exit", "ask", "read", "write", "save", "append", "wait", "pause", "sleep", "use",
    "import", "try", "fail", "error", "load", "every", "when", "move", "turn", "rotate", "keep", "play", "shake",
    "hide", "start", "run", "launch", "draw", "background", "screen", "page", "theme", "go", "title", "heading",
    "subtitle", "text", "label", "button", "checkbox", "toggle", "slider", "dropdown", "row", "column", "card",
    "scroll", "spacer", "divider", "image", "progress", "link", "call", "do", "reply", "respond", "serve", "open",
];

/// Parse a single expression (used by the interactive prompt to show values).
pub fn parse_expression(src: &str, known: &HashSet<String>) -> Option<Expr> {
    let toks = lex(src).ok()?;
    if let Some(Token { t: T::Word(w), .. }) = toks.first() {
        if STATEMENT_WORDS.contains(&w.as_str()) || known.contains(w) && !matches!(toks.get(1).map(|t| &t.t), Some(T::Sym(s)) if s == "(") {
            return None;
        }
    }
    let mut p = Parser { toks, pos: 0, funcs: known.clone(), open: Vec::new() };
    let e = p.expr().ok()?;
    p.skip_newlines();
    if p.at_eof() {
        Some(e)
    } else {
        None
    }
}

#[allow(dead_code)]
pub fn parse_program(src: &str) -> PResult<Vec<Stmt>> {
    parse_program_with(src, &HashSet::new())
}

pub fn parse_program_with(src: &str, known: &HashSet<String>) -> PResult<Vec<Stmt>> {
    let toks = lex(src)?;
    let mut funcs = known.clone();
    for i in 0..toks.len() {
        let at_start = i == 0 || toks[i - 1].t == T::Newline;
        if at_start && toks[i].t == T::Word("to".into()) {
            if let Some(Token { t: T::Word(name), .. }) = toks.get(i + 1) {
                funcs.insert(name.clone());
            }
        }
    }
    let mut p = Parser { toks, pos: 0, funcs, open: Vec::new() };
    p.skip_newlines();
    let mut out = Vec::new();
    while !p.at_eof() {
        if let Some(w) = p.peek_word() {
            if w == "end" || w == "otherwise" || w == "else" {
                return Err((p.line(), format!("This '{}' has no matching block to close", w)));
            }
        }
        out.push(p.statement()?);
        p.skip_newlines();
    }
    Ok(out)
}

impl Parser {
    // ---------- token helpers ----------
    fn peek(&self) -> &T {
        &self.toks[self.pos].t
    }
    fn peek_at(&self, n: usize) -> &T {
        let i = (self.pos + n).min(self.toks.len() - 1);
        &self.toks[i].t
    }
    fn peek_word(&self) -> Option<&str> {
        match self.peek() {
            T::Word(w) => Some(w.as_str()),
            _ => None,
        }
    }
    fn word_at(&self, n: usize) -> Option<&str> {
        match self.peek_at(n) {
            T::Word(w) => Some(w.as_str()),
            _ => None,
        }
    }
    fn is_word(&self, w: &str) -> bool {
        self.peek_word() == Some(w)
    }
    fn is_sym(&self, s: &str) -> bool {
        matches!(self.peek(), T::Sym(x) if x == s)
    }
    fn line(&self) -> usize {
        self.toks[self.pos].line
    }
    fn advance(&mut self) -> T {
        let t = self.toks[self.pos].t.clone();
        if self.pos < self.toks.len() - 1 {
            self.pos += 1;
        }
        t
    }
    fn at_eof(&self) -> bool {
        matches!(self.peek(), T::Eof)
    }
    fn at_line_end(&self) -> bool {
        matches!(self.peek(), T::Newline | T::Eof)
    }
    fn skip_newlines(&mut self) {
        while matches!(self.peek(), T::Newline) {
            self.advance();
        }
    }
    fn eat_word(&mut self, w: &str) -> bool {
        if self.is_word(w) {
            self.advance();
            true
        } else {
            false
        }
    }
    fn eat_any(&mut self, ws: &[&str]) -> Option<String> {
        if let Some(w) = self.peek_word() {
            if ws.contains(&w) {
                let w = w.to_string();
                self.advance();
                return Some(w);
            }
        }
        None
    }
    fn eat_sym(&mut self, s: &str) -> bool {
        if self.is_sym(s) {
            self.advance();
            true
        } else {
            false
        }
    }
    fn eat_article(&mut self) {
        self.eat_any(&["a", "an"]);
    }
    fn describe(&self) -> String {
        match self.peek() {
            T::Word(w) => format!("'{}'", w),
            T::Num(n) => format!("the number {}", n),
            T::Str(s) => format!("the text \"{}\"", s),
            T::Sym(s) => format!("'{}'", s),
            T::Possessive => "'s".into(),
            T::Newline => "the end of the line".into(),
            T::Eof => "the end of the program".into(),
        }
    }
    fn err<X>(&self, msg: impl Into<String>) -> PResult<X> {
        Err((self.line(), msg.into()))
    }
    fn expect_word(&mut self, w: &str) -> PResult<()> {
        if self.eat_word(w) {
            Ok(())
        } else {
            self.err(format!("I expected '{}' here, but found {}", w, self.describe()))
        }
    }
    fn expect_sym(&mut self, s: &str) -> PResult<()> {
        if self.eat_sym(s) {
            Ok(())
        } else {
            self.err(format!("I expected '{}' here, but found {}", s, self.describe()))
        }
    }
    fn name(&mut self) -> PResult<String> {
        match self.peek().clone() {
            T::Word(w) if !RESERVED.contains(&w.as_str()) => {
                self.advance();
                Ok(w)
            }
            _ => self.err(format!("I expected a name here, but found {}", self.describe())),
        }
    }
    fn end_line(&mut self) -> PResult<()> {
        self.eat_sym(":");
        if self.at_line_end() {
            Ok(())
        } else {
            self.err(format!("I didn't expect {} here. Each command should be on its own line.", self.describe()))
        }
    }

    // ---------- blocks ----------
    fn block(&mut self, stops: &[&str]) -> PResult<Vec<Stmt>> {
        let mut out = Vec::new();
        self.skip_newlines();
        loop {
            if self.at_eof() {
                return match self.open.last() {
                    Some((l, w)) => Err((*l, format!("This '{}' block is missing its 'end'. Add a line that says: end", w))),
                    None => self.err("This block is missing its 'end'"),
                };
            }
            if let Some(w) = self.peek_word() {
                if stops.contains(&w) {
                    break;
                }
                if w == "if" && stops.contains(&"if it fails") && self.word_at(1) == Some("it") && self.word_at(2) == Some("fails") {
                    break;
                }
            }
            out.push(self.statement()?);
            self.skip_newlines();
        }
        Ok(out)
    }
    fn close_block(&mut self) -> PResult<()> {
        self.expect_word("end")?;
        // optional "end if", "end repeat", etc.
        if let Some(_) = self.peek_word() {
            if !self.at_line_end() {
                self.advance();
            }
        }
        Ok(())
    }
    fn body(&mut self) -> PResult<Vec<Stmt>> {
        self.eat_sym(":");
        if !self.at_line_end() {
            let s = self.statement_inline()?;
            return Ok(vec![s]);
        }
        let b = self.block(&["end"])?;
        self.close_block()?;
        Ok(b)
    }

    // ---------- statements ----------
    fn statement(&mut self) -> PResult<Stmt> {
        let s = self.statement_inline()?;
        if !matches!(s.kind, S::If(..)) {
            self.end_line()?;
        } else if !self.at_line_end() {
            self.end_line()?;
        }
        Ok(s)
    }

    fn statement_inline(&mut self) -> PResult<Stmt> {
        let line = self.line();
        let word = self.peek_word().unwrap_or("").to_string();
        self.open.push((line, word));
        let kind = self.statement_kind();
        self.open.pop();
        Ok(Stmt { line, kind: kind? })
    }

    fn statement_kind(&mut self) -> PResult<S> {
        let w = match self.peek().clone() {
            T::Word(w) => w,
            T::Eof => return self.err("The program ended unexpectedly"),
            _ => {
                let e = self.expr()?;
                return Ok(S::Expr(e));
            }
        };
        match w.as_str() {
            "set" => {
                self.advance();
                let target = self.target()?;
                if !self.eat_word("to") && !self.eat_sym("=") && !self.eat_word("as") {
                    return self.err(format!("I expected 'to' after 'set ...', like: set score to 10. Found {}", self.describe()));
                }
                let e = self.expr()?;
                Ok(S::Set(target, e))
            }
            "let" | "var" => {
                self.advance();
                let target = self.target()?;
                if !self.eat_sym("=") && !self.eat_word("be") && !self.eat_word("to") {
                    return self.err("I expected '=' or 'be' here");
                }
                Ok(S::Set(target, self.expr()?))
            }
            "remember" => {
                self.advance();
                let n = self.name()?;
                if !self.eat_word("as") && !self.eat_word("is") && !self.eat_sym("=") {
                    return self.err("I expected 'as' here, like: remember score as 0");
                }
                Ok(S::Remember(n, self.expr()?))
            }
            "say" | "print" | "show" if !(w == "show" && matches!(self.word_at(1), Some("message") | Some("window") | Some("screen"))) => {
                self.advance();
                let mut items = vec![self.expr()?];
                while self.eat_sym(",") {
                    items.push(self.expr()?);
                }
                Ok(S::Say(items))
            }
            "if" => self.if_stmt(),
            "repeat" => {
                self.advance();
                if self.eat_word("while") {
                    let c = self.expr()?;
                    return Ok(S::While(c, self.body()?, false));
                }
                if self.eat_word("until") {
                    let c = self.expr()?;
                    return Ok(S::While(c, self.body()?, true));
                }
                if self.eat_word("forever") || self.at_line_end() {
                    return Ok(S::Forever(self.body()?));
                }
                let n = self.expr()?;
                if !self.eat_word("times") && !self.eat_word("time") {
                    return self.err("I expected 'times' here, like: repeat 5 times");
                }
                Ok(S::Times(n, self.body()?))
            }
            "while" => {
                self.advance();
                let c = self.expr()?;
                self.eat_word("do");
                Ok(S::While(c, self.body()?, false))
            }
            "until" => {
                self.advance();
                let c = self.expr()?;
                Ok(S::While(c, self.body()?, true))
            }
            "forever" => {
                self.advance();
                Ok(S::Forever(self.body()?))
            }
            "for" => {
                self.advance();
                self.eat_word("each");
                self.eat_word("every");
                let v = self.name()?;
                let mut v2 = None;
                if self.eat_word("and") || self.eat_sym(",") {
                    v2 = Some(self.name()?);
                }
                if self.eat_word("from") {
                    let a = self.expr()?;
                    if !self.eat_word("to") && !self.eat_word("through") {
                        return self.err("I expected 'to' here, like: for each n from 1 to 10");
                    }
                    let b = self.expr()?;
                    let step = if self.eat_word("by") || self.eat_word("step") { Some(self.expr()?) } else { None };
                    return Ok(S::ForRange(v, a, b, step, self.body()?));
                }
                if !self.eat_word("in") && !self.eat_word("of") {
                    return self.err("I expected 'in' here, like: for each fruit in fruits");
                }
                let e = self.expr()?;
                Ok(S::ForEach(v, v2, e, self.body()?))
            }
            "add" | "subtract" | "multiply" | "divide" | "increase" | "decrease" => self.change_stmt(&w),
            "remove" | "delete" if !(self.word_at(1) == Some("file")) => {
                self.advance();
                if self.eat_word("everything") || self.eat_word("all") {
                    self.expect_word("from")?;
                    let t = self.target()?;
                    if self.eat_word("table") {
                        return Ok(S::DbClear(t, self.additive()?));
                    }
                    return Ok(S::Set(t.clone(), Expr::Call("__empty_like".into(), vec![t])));
                }
                let e = self.expr()?;
                self.expect_word("from")?;
                let t = self.target()?;
                if self.eat_word("table") {
                    return Ok(S::DbDelete(e, t, self.additive()?));
                }
                Ok(S::Remove(e, t))
            }
            "clear" | "empty" => {
                self.advance();
                let t = self.target()?;
                Ok(S::Set(t.clone(), Expr::Call("__empty_like".into(), vec![t])))
            }
            "insert" | "put" if (self.word_at(1) != Some("a") && self.word_at(1) != Some("camera")) || w == "insert" => {
                self.advance();
                let e = self.expr()?;
                if !self.eat_word("into") && !self.eat_word("in") {
                    return self.err("I expected 'into' here, like: insert 5 into numbers at 1");
                }
                let t = self.target()?;
                let at = if self.eat_word("at") {
                    self.eat_word("position");
                    Some(self.expr()?)
                } else {
                    None
                };
                Ok(S::Insert(e, t, at))
            }
            "sort" => {
                self.advance();
                let t = self.target()?;
                let by = if self.eat_word("by") { Some(self.name_any()?) } else { None };
                let desc = self.eat_any(&["descending", "backwards", "reversed"]).is_some();
                self.eat_any(&["ascending"]);
                Ok(S::Sort(t, by, desc))
            }
            "reverse" => {
                self.advance();
                Ok(S::Reverse(self.target()?))
            }
            "shuffle" => {
                self.advance();
                Ok(S::Shuffle(self.target()?))
            }
            "make" | "create" => self.make_stmt(),
            "to" | "define" => {
                self.advance();
                let name = self.name()?;
                self.funcs.insert(name.clone());
                self.eat_word("with");
                self.eat_word("using");
                let mut params = Vec::new();
                while !self.at_line_end() && !self.is_sym(":") {
                    params.push(Rc::from(self.name()?.as_str()));
                    if !self.eat_word("and") {
                        self.eat_sym(",");
                    }
                }
                let body = self.block(&["end"])?;
                self.close_block()?;
                Ok(S::Func(Rc::new(FuncDef { name, params, body })))
            }
            "give" => {
                self.advance();
                self.expect_word("back")?;
                if self.at_line_end() {
                    return Ok(S::Return(None));
                }
                Ok(S::Return(Some(self.expr()?)))
            }
            "return" => {
                self.advance();
                if self.at_line_end() {
                    return Ok(S::Return(None));
                }
                Ok(S::Return(Some(self.expr()?)))
            }
            "stop" => {
                self.advance();
                if self.eat_word("game") {
                    return Ok(S::StopGame);
                }
                if self.eat_any(&["sounds", "sound", "music"]).is_some() {
                    return Ok(S::StopSounds);
                }
                if self.eat_word("all") {
                    self.eat_any(&["sounds", "sound", "music"]);
                    return Ok(S::StopSounds);
                }
                if self.eat_any(&["program", "app", "everything"]).is_some() {
                    return Ok(S::Quit);
                }
                self.eat_any(&["loop", "repeating"]);
                Ok(S::Break)
            }
            "break" => {
                self.advance();
                Ok(S::Break)
            }
            "resume" | "restart" | "unpause" => {
                self.advance();
                self.eat_any(&["game", "playing"]);
                Ok(S::ResumeGame)
            }
            "pause" if self.word_at(1) == Some("game") => {
                self.advance();
                self.advance();
                Ok(S::StopGame)
            }
            "continue" if self.word_at(1) == Some("game") => {
                self.advance();
                self.advance();
                Ok(S::ResumeGame)
            }
            "skip" | "continue" | "next" => {
                self.advance();
                self.eat_any(&["to", "next", "one", "item"]);
                self.eat_any(&["next", "one", "item"]);
                Ok(S::Continue)
            }
            "quit" | "exit" => {
                self.advance();
                self.eat_any(&["program", "app", "game"]);
                Ok(S::Quit)
            }
            "ask" => {
                self.advance();
                let q = self.additive()?;
                if self.eat_word("and") {
                    self.eat_any(&["store", "save", "put", "keep"]);
                    self.eat_word("it");
                    self.eat_any(&["in", "into", "as"]);
                } else if !self.eat_word("into") && !self.eat_word("as") {
                    return self.err("I expected 'and store it in' here, like: ask \"Name?\" and store it in name");
                }
                Ok(S::Ask(q, self.target()?))
            }
            "read" => {
                self.advance();
                self.eat_word("file");
                let f = self.additive()?;
                if !self.eat_word("into") && !self.eat_word("as") {
                    return self.err("I expected 'into' here, like: read file \"notes.txt\" into notes");
                }
                Ok(S::ReadFile(f, self.target()?))
            }
            "write" | "save" | "append" => {
                self.advance();
                let e = self.expr()?;
                if !self.eat_word("to") && !self.eat_word("into") && !self.eat_word("in") {
                    return self.err("I expected 'to' here, like: write notes to file \"notes.txt\"");
                }
                self.eat_word("end");
                self.eat_word("of");
                if self.eat_word("file") {
                    let f = self.expr()?;
                    return Ok(S::WriteFile(e, f, w == "append"));
                }
                let f = self.unary()?;
                if self.eat_word("table") {
                    let t = self.additive()?;
                    return Ok(S::DbSave(e, f, t));
                }
                Ok(S::WriteFile(e, f, w == "append"))
            }
            "delete" => {
                self.advance();
                self.expect_word("file")?;
                Ok(S::DeleteFile(self.expr()?))
            }
            "wait" | "pause" | "sleep" => {
                self.advance();
                self.eat_word("for");
                let e = self.expr()?;
                let mult = match self.eat_any(&["second", "seconds", "sec", "secs", "millisecond", "milliseconds", "ms", "minute", "minutes"]) {
                    Some(u) if u.starts_with("milli") || u == "ms" => 0.001,
                    Some(u) if u.starts_with("minute") => 60.0,
                    _ => 1.0,
                };
                Ok(S::Wait(e, mult))
            }
            "use" | "import" => {
                self.advance();
                let n = self.name_any()?;
                Ok(S::Use(n))
            }
            "try" => {
                self.advance();
                self.eat_sym(":");
                let a = self.block(&["if it fails", "otherwise", "end"])?;
                let mut b = Vec::new();
                if self.is_word("if") {
                    self.advance();
                    self.advance();
                    self.advance();
                    self.eat_word("then");
                    b = self.block(&["end"])?;
                } else if self.eat_word("otherwise") {
                    b = self.block(&["end"])?;
                }
                self.close_block()?;
                Ok(S::Try(a, b))
            }
            "fail" | "error" => {
                self.advance();
                self.eat_word("with");
                Ok(S::Fail(self.expr()?))
            }
            // ----- games -----
            "load" => {
                self.advance();
                self.eat_article();
                let kind = self.eat_any(&["image", "picture", "sound", "music", "song", "model", "mesh"]).unwrap_or_else(|| "image".into());
                if kind == "model" || kind == "mesh" {
                    let path = self.additive()?;
                    self.expect_word("as")?;
                    return Ok(S::LoadModel(path, self.name()?));
                }
                let path = self.additive()?;
                self.expect_word("as")?;
                let n = self.name()?;
                if kind == "sound" || kind == "music" || kind == "song" {
                    Ok(S::LoadSound(path, n))
                } else {
                    Ok(S::LoadImage(path, n))
                }
            }
            "every" => {
                self.advance();
                if self.eat_word("frame") || self.eat_word("tick") {
                    return Ok(S::EveryFrame(self.body()?));
                }
                if self.is_word("second") {
                    self.advance();
                    return Ok(S::Every(Expr::Num(1.0), self.body()?));
                }
                let e = self.expr()?;
                let mult = match self.eat_any(&["second", "seconds", "millisecond", "milliseconds", "ms", "frames"]) {
                    Some(u) if u.starts_with("milli") || u == "ms" => 0.001,
                    _ => 1.0,
                };
                let e = if mult != 1.0 { Expr::Binary(Op::Mul, Box::new(e), Box::new(Expr::Num(mult))) } else { e };
                Ok(S::Every(e, self.body()?))
            }
            "when" if matches!(self.word_at(1), Some("someone") | Some("anyone") | Some("somebody") | Some("a")) && !(self.word_at(1) == Some("a") && self.word_at(2) == Some("key")) => {
                self.advance();
                self.eat_any(&["someone", "anyone", "somebody", "a", "user", "visitor"]);
                let verb = self.name_any()?;
                let method = match verb.as_str() {
                    "visits" | "opens" | "gets" | "loads" | "views" => Some("GET".to_string()),
                    "sends" | "posts" | "submits" | "creates" => Some("POST".to_string()),
                    "updates" | "puts" | "changes" => Some("PUT".to_string()),
                    "deletes" | "removes" => Some("DELETE".to_string()),
                    "requests" | "calls" | "uses" => None,
                    other => return self.err(format!("I don't understand 'when someone {}'. Try: when someone visits \"/\"", other)),
                };
                self.eat_any(&["to", "at"]);
                self.eat_word("page");
                // "/products/{id}" is a pattern, so the braces are kept as they are
                let path = match self.peek().clone() {
                    T::Str(raw) => {
                        self.advance();
                        Expr::Str(raw.replace("{{", "{").replace("}}", "}"))
                    }
                    _ => self.additive()?,
                };
                Ok(S::Route(method, path, self.body()?))
            }
            "reply" | "respond" | "answer" => {
                self.advance();
                self.eat_word("with");
                let is_error = self.eat_word("error");
                let is_file = !is_error && self.eat_word("file");
                let e = self.additive()?;
                let mut kind = None;
                let mut status = None;
                loop {
                    if self.eat_word("as") {
                        kind = Some(self.name_any()?);
                    } else if self.eat_word("status") || self.eat_word("code") {
                        status = Some(self.additive()?);
                    } else if self.eat_sym(",") || self.eat_word("and") {
                    } else {
                        break;
                    }
                }
                Ok(S::Reply(e, kind, status, is_error, is_file))
            }
            "serve" => {
                self.advance();
                self.eat_any(&["files", "folder", "static"]);
                self.eat_any(&["from", "in"]);
                self.eat_word("folder");
                Ok(S::ServeFiles(self.additive()?))
            }
            "open" => {
                self.advance();
                self.eat_article();
                if !self.eat_word("database") && !self.eat_word("db") {
                    return self.err("I can open a database, like: open database \"shop.db\" as db");
                }
                let path = if self.is_word("as") { Expr::Str(":memory:".into()) } else { self.additive()? };
                self.expect_word("as")?;
                Ok(S::OpenDb(path, self.name()?))
            }
            "put" | "place" | "point" | "move" if self.word_at(1) == Some("camera") => {
                self.advance();
                self.advance();
                let mut at = None;
                let mut look = None;
                if self.eat_word("at") || self.eat_word("to") {
                    if w == "point" {
                        look = Some(self.triple()?);
                    } else {
                        at = Some(self.triple()?);
                    }
                }
                if self.eat_any(&["looking", "facing", "pointing"]).is_some() {
                    self.eat_any(&["at", "toward", "towards"]);
                    look = Some(self.triple()?);
                }
                Ok(S::Camera(at, look))
            }
            "when" => {
                self.advance();
                if self.eat_word("mouse") {
                    self.eat_word("is");
                    self.eat_any(&["clicked", "pressed", "tapped"]);
                    return Ok(S::WhenMouse(self.body()?));
                }
                if self.eat_any(&["clicked", "tapped"]).is_some() {
                    return Ok(S::WhenMouse(self.body()?));
                }
                let key = match self.advance() {
                    T::Word(k) => k,
                    T::Str(k) => k.to_lowercase(),
                    _ => return self.err("I expected a key name here, like: when space key is pressed"),
                };
                self.eat_word("key");
                self.eat_word("is");
                self.eat_any(&["pressed", "hit", "down"]);
                Ok(S::WhenKey(key, self.body()?))
            }
            "move" => {
                self.advance();
                let t = self.target()?;
                if self.eat_word("to") {
                    let (x, y) = self.pair()?;
                    let z = if self.eat_sym(",") { Some(self.additive()?) } else { None };
                    return Ok(S::MoveTo(t, x, y, z));
                }
                let dir = match self.eat_any(&["left", "right", "up", "down", "forward", "forwards", "ahead"]) {
                    Some(d) => match d.as_str() {
                        "left" => Dir::Left,
                        "right" => Dir::Right,
                        "up" => Dir::Up,
                        "down" => Dir::Down,
                        _ => Dir::Forward,
                    },
                    None => return self.err("I expected a direction here: left, right, up, down or forward"),
                };
                self.eat_word("by");
                let e = self.expr()?;
                self.eat_any(&["pixels", "pixel", "steps"]);
                let per = self.per_second();
                Ok(S::Move(t, dir, e, per))
            }
            "turn" | "rotate" => {
                self.advance();
                let t = self.target()?;
                let left = self.eat_word("left").is_some_and_true();
                self.eat_word("right");
                if self.eat_word("to") {
                    let e = self.expr()?;
                    self.eat_any(&["degrees", "degree"]);
                    return Ok(S::Turn(t, e, false, true));
                }
                self.eat_word("by");
                let mut e = self.expr()?;
                if left {
                    e = Expr::Neg(Box::new(e));
                }
                self.eat_any(&["degrees", "degree"]);
                let per = self.per_second();
                Ok(S::Turn(t, e, per, false))
            }
            "keep" => {
                self.advance();
                let t = self.target()?;
                self.eat_any(&["inside", "in", "on", "within"]);
                self.eat_any(&["window", "screen"]);
                Ok(S::KeepInside(t))
            }
            "play" => {
                self.advance();
                self.eat_any(&["sound", "music"]);
                let e = self.additive()?;
                let looping = self.eat_any(&["looping", "forever", "on"]).is_some();
                self.eat_word("repeat");
                Ok(S::Play(e, looping))
            }
            "shake" => {
                self.advance();
                self.eat_any(&["screen", "window", "camera"]);
                Ok(S::Shake)
            }
            "show" => {
                self.advance();
                if self.eat_word("message") {
                    return Ok(S::ShowMessage(self.expr()?));
                }
                if self.eat_word("screen") {
                    return Ok(S::GoTo(self.expr()?));
                }
                self.eat_word("window");
                Ok(S::StartApp)
            }
            "hide" => {
                self.advance();
                self.eat_word("message");
                Ok(S::HideMessage)
            }
            "start" | "run" | "launch" if matches!(self.word_at(1), Some("server") | Some("web")) => {
                self.advance();
                self.eat_word("web");
                self.advance();
                let port = if self.eat_word("on") || self.eat_word("at") {
                    self.eat_word("port");
                    Some(self.additive()?)
                } else {
                    None
                };
                Ok(S::StartServer(port))
            }
            "start" | "run" | "launch" => {
                self.advance();
                match self.eat_any(&["game", "app", "application", "program"]) {
                    Some(k) if k == "game" => Ok(S::StartGame),
                    Some(_) => Ok(S::StartApp),
                    None => Ok(S::StartApp),
                }
            }
            "draw" => self.draw_stmt(),
            "background" => {
                self.advance();
                self.eat_any(&["is", "color", "colour"]);
                self.eat_word("to");
                Ok(S::Background(self.color_expr()?))
            }
            // ----- apps -----
            "screen" | "page" => {
                self.advance();
                let title = self.additive()?;
                let mut icon = None;
                if self.eat_word("with") {
                    self.expect_word("icon")?;
                    if let T::Str(s) = self.advance() {
                        icon = Some(s);
                    }
                }
                let b = self.block(&["end"])?;
                self.close_block()?;
                Ok(S::Screen(title, icon, b))
            }
            "theme" => {
                self.advance();
                self.eat_word("is");
                Ok(S::Theme(self.name_any()?))
            }
            "go" => {
                self.advance();
                self.eat_word("to");
                self.eat_any(&["screen", "page"]);
                Ok(S::GoTo(self.expr()?))
            }
            "title" | "heading" | "subtitle" => {
                self.advance();
                let e = self.expr()?;
                let mut st = self.style()?;
                if w != "title" && st.size.is_none() {
                    st.size = Some(Expr::Num(if w == "heading" { 20.0 } else { 16.0 }));
                }
                Ok(S::Widget(Widget::Title(e, st)))
            }
            "text" | "label" | "paragraph" if !matches!(self.word_at(1), Some("field") | Some("box") | Some("input") | Some("area")) => {
                self.advance();
                let e = self.additive()?;
                Ok(S::Widget(Widget::Text(e, self.style()?)))
            }
            "text" | "input" | "field" => {
                self.advance();
                let area = self.eat_word("area");
                self.eat_any(&["field", "box", "input"]);
                self.expect_word("bound")?;
                self.expect_word("to")?;
                let t = self.target()?;
                let st = self.style()?;
                if area {
                    return Ok(S::Widget(Widget::TextArea(t, st)));
                }
                let mut submit = None;
                if self.eat_word("when") {
                    self.eat_any(&["submitted", "entered", "done"]);
                    submit = Some(self.body()?);
                }
                Ok(S::Widget(Widget::TextField(t, st, submit)))
            }
            "button" => {
                self.advance();
                let label = self.additive()?;
                let st = self.style()?;
                let body = if self.eat_word("when") {
                    self.eat_any(&["clicked", "pressed", "tapped"]);
                    self.body()?
                } else {
                    Vec::new()
                };
                Ok(S::Widget(Widget::Button(label, st, body)))
            }
            "checkbox" | "check" => {
                self.advance();
                self.eat_word("box");
                let label = if self.is_word("bound") { None } else { Some(self.additive()?) };
                self.expect_word("bound")?;
                self.expect_word("to")?;
                let t = self.target()?;
                Ok(S::Widget(Widget::Checkbox(label, t, self.style()?)))
            }
            "toggle" | "switch" => {
                self.advance();
                let label = self.additive()?;
                self.expect_word("bound")?;
                self.expect_word("to")?;
                let t = self.target()?;
                Ok(S::Widget(Widget::Toggle(label, t, self.style()?)))
            }
            "slider" => {
                self.advance();
                let label = self.additive()?;
                self.expect_word("from")?;
                let a = self.additive()?;
                self.expect_word("to")?;
                let b = self.additive()?;
                self.expect_word("bound")?;
                self.expect_word("to")?;
                let t = self.target()?;
                Ok(S::Widget(Widget::Slider(label, a, b, t, self.style()?)))
            }
            "dropdown" | "choice" | "picker" => {
                self.advance();
                let label = self.additive()?;
                if !self.eat_word("from") && !self.eat_word("with") {
                    return self.err("I expected 'from' here, like: dropdown \"Size\" from sizes bound to choice");
                }
                self.eat_word("options");
                let opts = self.additive()?;
                self.expect_word("bound")?;
                self.expect_word("to")?;
                let t = self.target()?;
                Ok(S::Widget(Widget::Dropdown(label, opts, t, self.style()?)))
            }
            "row" | "column" | "card" | "box" | "group" => {
                self.advance();
                let st = self.style()?;
                let b = self.block(&["end"])?;
                self.close_block()?;
                Ok(S::Widget(match w.as_str() {
                    "row" => Widget::Row(b, st),
                    "column" => Widget::Column(b, st),
                    _ => Widget::Card(b, st),
                }))
            }
            "scroll" | "scrolling" => {
                self.advance();
                self.eat_any(&["area", "box"]);
                let b = self.block(&["end"])?;
                self.close_block()?;
                Ok(S::Widget(Widget::Scroll(b)))
            }
            "spacer" | "space" | "gap" => {
                self.advance();
                let e = if self.at_line_end() { None } else { Some(self.additive()?) };
                Ok(S::Widget(Widget::Spacer(e)))
            }
            "divider" | "separator" => {
                self.advance();
                Ok(S::Widget(Widget::Divider))
            }
            "image" | "picture" => {
                self.advance();
                let e = self.additive()?;
                let size = if self.eat_word("sized") || self.eat_word("size") { Some(self.by_pair()?) } else { None };
                Ok(S::Widget(Widget::Image(e, size)))
            }
            "progress" => {
                self.advance();
                self.eat_word("bar");
                let e = self.additive()?;
                Ok(S::Widget(Widget::Progress(e, self.style()?)))
            }
            "link" => {
                self.advance();
                let a = self.additive()?;
                self.expect_word("to")?;
                Ok(S::Widget(Widget::Link(a, self.additive()?)))
            }
            "call" | "do" => {
                self.advance();
                let n = self.name()?;
                let mut args = Vec::new();
                if self.eat_word("with") {
                    args.push(self.expr()?);
                    while self.eat_sym(",") || self.eat_word("and") {
                        args.push(self.expr()?);
                    }
                }
                Ok(S::Expr(Expr::Call(n, args)))
            }
            _ => {
                if self.funcs.contains(&w) && !matches!(self.peek_at(1), T::Sym(s) if s == "=") && !matches!(self.peek_at(1), T::Possessive) {
                    self.advance();
                    let mut args = Vec::new();
                    if self.is_sym("(") {
                        self.advance();
                        if !self.is_sym(")") {
                            args.push(self.expr()?);
                            while self.eat_sym(",") {
                                args.push(self.expr()?);
                            }
                        }
                        self.expect_sym(")")?;
                    } else if !self.at_line_end() {
                        self.eat_word("with");
                        args.push(self.expr()?);
                        while self.eat_sym(",") {
                            args.push(self.expr()?);
                        }
                    }
                    return Ok(S::Expr(Expr::Call(w, args)));
                }
                // x = 5 style assignment
                let save = self.pos;
                if let Ok(t) = self.target() {
                    if self.eat_sym("=") {
                        return Ok(S::Set(t, self.expr()?));
                    }
                }
                self.pos = save;
                if matches!(self.peek_at(1), T::Sym(s) if s == "(") {
                    return Ok(S::Expr(self.expr()?));
                }
                let known = [
                    "set", "say", "if", "repeat", "for", "add", "remove", "make", "to", "give", "ask", "read", "write",
                    "wait", "use", "try", "move", "play", "draw", "button", "text", "title", "row", "column",
                    "screen", "start", "every", "when", "show", "load", "sort", "while", "remember", "stop",
                ];
                if suggest(&w, &known).is_none() && (self.at_line_end() || (self.starts_expr_at(1) && !matches!(self.peek_at(1), T::Word(x) if RESERVED.contains(&x.as_str())))) {
                    // probably a command from a file brought in with 'use'
                    self.advance();
                    let mut args = Vec::new();
                    if !self.at_line_end() {
                        self.eat_word("with");
                        args.push(self.expr()?);
                        while self.eat_sym(",") {
                            args.push(self.expr()?);
                        }
                    }
                    return Ok(S::Expr(Expr::Call(w, args)));
                }
                let hint = suggest(&w, &known).map(|s| format!(" Did you mean '{}'?", s)).unwrap_or_default();
                self.err(format!(
                    "I don't know the command '{}'.{} Lines start with a command like set, say, if, repeat, make or the name of something you defined with 'to'.",
                    w, hint
                ))
            }
        }
    }

    fn per_second(&mut self) -> bool {
        if self.is_word("per") || self.is_word("each") || self.is_word("every") {
            if matches!(self.word_at(1), Some("second") | Some("sec")) {
                self.advance();
                self.advance();
                return true;
            }
        }
        false
    }

    fn if_stmt(&mut self) -> PResult<S> {
        self.advance();
        let cond = self.expr()?;
        self.eat_word("then");
        self.eat_sym(":");
        let mut branches = Vec::new();
        if !self.at_line_end() {
            // single line form
            let s = self.statement_inline()?;
            let mut els = None;
            if self.eat_word("otherwise") || self.eat_word("else") {
                els = Some(vec![self.statement_inline()?]);
            }
            branches.push((cond, vec![s]));
            return Ok(S::If(branches, els));
        }
        let b = self.block(&["otherwise", "else", "end"])?;
        branches.push((cond, b));
        let mut els = None;
        loop {
            if self.eat_word("otherwise") || self.eat_word("else") {
                if self.eat_word("if") {
                    let c = self.expr()?;
                    self.eat_word("then");
                    self.eat_sym(":");
                    let b = self.block(&["otherwise", "else", "end"])?;
                    branches.push((c, b));
                    continue;
                }
                self.eat_sym(":");
                els = Some(self.block(&["end"])?);
            }
            break;
        }
        self.close_block()?;
        Ok(S::If(branches, els))
    }

    fn change_stmt(&mut self, w: &str) -> PResult<S> {
        self.advance();
        match w {
            "add" => {
                let e = self.expr()?;
                self.expect_word("to")?;
                let t = self.target()?;
                let e = self.per_second_wrap(e);
                Ok(S::Change(Change::Add, e, t))
            }
            "subtract" => {
                let e = self.expr()?;
                if !self.eat_word("from") {
                    return self.err("I expected 'from' here, like: subtract 1 from lives");
                }
                let t = self.target()?;
                let e = self.per_second_wrap(e);
                Ok(S::Change(Change::Sub, e, t))
            }
            _ => {
                let t = self.target()?;
                self.expect_word("by")?;
                let e = self.expr()?;
                let e = self.per_second_wrap(e);
                let op = match w {
                    "multiply" => Change::Mul,
                    "divide" => Change::Div,
                    "increase" => Change::Add,
                    _ => Change::Sub,
                };
                Ok(S::Change(op, e, t))
            }
        }
    }

    fn per_second_wrap(&mut self, e: Expr) -> Expr {
        if self.per_second() {
            Expr::Binary(Op::Mul, Box::new(e), Box::new(Expr::Call("frame_time".into(), vec![])))
        } else {
            e
        }
    }

    fn make_stmt(&mut self) -> PResult<S> {
        self.advance();
        // make player fall / make ground solid / make camera follow car
        let save = self.pos;
        if let Ok(t) = self.target() {
            if self.eat_word("follow") || self.eat_word("chase") {
                let who = self.expr()?;
                let off = if self.eat_word("from") || self.eat_word("at") {
                    self.eat_word("offset");
                    Some(self.triple()?)
                } else {
                    None
                };
                let _ = t;
                return Ok(S::CameraFollow(who, off));
            }
            if let Some(flag) = self.eat_any(&["fall", "solid", "bouncy", "bounce", "float", "still", "stop", "fly"]) {
                if flag == "stop" {
                    self.eat_any(&["falling", "moving"]);
                }
                return Ok(S::Flag(t, flag));
            }
        }
        self.pos = save;
        self.eat_article();
        self.eat_any(&["new"]);
        let kind = self.name_any()?;
        if matches!(kind.as_str(), "cube" | "sphere" | "plane" | "cylinder" | "model" | "pyramid" | "block") {
            let mut spec = Spec3D { name: None, shape: kind.clone(), size: vec![], color: None, at: None, model: None };
            if spec.shape == "block" {
                spec.shape = "cube".into();
            }
            loop {
                if self.at_line_end() {
                    break;
                }
                if self.eat_any(&["called", "named"]).is_some() {
                    spec.name = Some(self.name()?);
                } else if self.eat_word("from") || self.eat_word("using") {
                    spec.model = Some(self.additive()?);
                } else if self.eat_word("sized") || self.eat_word("size") {
                    spec.size.push(self.additive()?);
                    while self.eat_word("by") || self.eat_word("x") {
                        spec.size.push(self.additive()?);
                    }
                } else if self.eat_word("colored") || self.eat_word("color") || self.eat_word("in") {
                    spec.color = Some(self.color_expr()?);
                } else if self.is_color_word() {
                    spec.color = Some(self.color_expr()?);
                } else if self.eat_word("at") {
                    spec.at = Some(self.triple()?);
                } else if self.eat_sym(",") || self.eat_word("and") {
                } else {
                    return self.err(format!("I don't understand {} here. Try: make a cube called box sized 2 colored red at 0, 1, 0", self.describe()));
                }
            }
            return Ok(S::Make3D(spec));
        }
        match kind.as_str() {
            "list" => {
                self.eat_any(&["called", "named"]);
                let n = self.name()?;
                let mut items = Vec::new();
                if self.eat_word("with") || self.eat_word("of") || self.eat_word("containing") {
                    items.push(self.expr()?);
                    while self.eat_sym(",") {
                        items.push(self.expr()?);
                    }
                }
                Ok(S::MakeList(n, items))
            }
            "map" | "thing" | "object" | "record" | "dictionary" | "box" if !(kind == "box" && !self.is_word("called")) => {
                self.eat_any(&["called", "named"]);
                let n = self.name()?;
                let mut entries = Vec::new();
                if self.eat_word("with") {
                    loop {
                        let k = match self.advance() {
                            T::Word(k) => k,
                            T::Str(k) => k,
                            _ => return self.err("I expected a property name here, like: with name \"Sam\", age 30"),
                        };
                        self.eat_any(&["is", "of", "as"]);
                        self.eat_sym(":");
                        self.eat_sym("=");
                        let v = self.expr()?;
                        entries.push((k, v));
                        if !self.eat_sym(",") {
                            break;
                        }
                    }
                }
                Ok(S::MakeMap(n, entries))
            }
            "sprite" | "object2d" => {
                let mut spec = SpriteSpec { name: None, image: None, shape: None, size: None, color: None, at: None };
                loop {
                    if self.at_line_end() {
                        break;
                    }
                    if self.eat_any(&["called", "named"]).is_some() {
                        spec.name = Some(self.name()?);
                    } else if self.eat_word("from") || self.eat_word("using") {
                        self.eat_any(&["image", "picture"]);
                        spec.image = Some(self.additive()?);
                    } else if self.eat_word("as") {
                        self.eat_article();
                        let sh = self.name_any()?;
                        spec.shape = Some(match sh.as_str() {
                            "circle" | "ball" | "dot" => "circle".into(),
                            _ => "box".into(),
                        });
                    } else if self.eat_word("sized") || self.eat_word("size") {
                        spec.size = Some(self.by_pair()?);
                    } else if self.eat_word("colored") || self.eat_word("color") || self.eat_word("in") {
                        spec.color = Some(self.color_expr()?);
                    } else if self.is_color_word() {
                        spec.color = Some(self.color_expr()?);
                    } else if self.eat_word("at") {
                        spec.at = Some(self.pair()?);
                    } else if self.eat_sym(",") || self.eat_word("and") {
                    } else {
                        return self.err(format!("I don't understand {} in this sprite. Try: make a sprite called hero as a box sized 40 by 40 colored blue at 100, 200", self.describe()));
                    }
                }
                Ok(S::MakeSprite(spec))
            }
            "window" | "app" => {
                self.eat_any(&["called", "named", "titled"]);
                let title = self.additive()?;
                let size = if self.eat_word("sized") || self.eat_word("size") { Some(self.by_pair()?) } else { None };
                Ok(S::Window(title, size))
            }
            other => self.err(format!(
                "I don't know how to make '{}'. You can make a list, a map, a thing, a sprite or a window.",
                other
            )),
        }
    }

    fn draw_stmt(&mut self) -> PResult<S> {
        self.advance();
        self.eat_article();
        let kind = self.name_any()?;
        match kind.as_str() {
            "text" | "words" => {
                let t = self.additive()?;
                self.expect_word("at")?;
                let (x, y) = self.pair()?;
                let mut size = None;
                let mut color = None;
                loop {
                    if self.eat_word("size") || self.eat_word("sized") {
                        size = Some(self.additive()?);
                    } else if self.eat_word("colored") || self.eat_word("in") || self.eat_word("color") {
                        color = Some(self.color_expr()?);
                    } else if self.is_color_word() {
                        color = Some(self.color_expr()?);
                    } else if self.eat_sym(",") {
                    } else {
                        break;
                    }
                }
                Ok(S::Draw(Draw::Text(t, x, y, size, color)))
            }
            "box" | "rectangle" | "rect" | "square" => {
                self.expect_word("at")?;
                let (x, y) = self.pair()?;
                let mut size = (Expr::Num(10.0), Expr::Num(10.0));
                let mut color = None;
                let mut outline = false;
                loop {
                    if self.eat_word("sized") || self.eat_word("size") {
                        size = self.by_pair()?;
                    } else if self.eat_word("colored") || self.eat_word("in") || self.eat_word("color") {
                        color = Some(self.color_expr()?);
                    } else if self.is_color_word() {
                        color = Some(self.color_expr()?);
                    } else if self.eat_word("outline") || self.eat_word("outlined") {
                        outline = true;
                    } else if self.eat_sym(",") {
                    } else {
                        break;
                    }
                }
                Ok(S::Draw(Draw::Rect(x, y, size.0, size.1, color, outline)))
            }
            "circle" | "ball" | "dot" => {
                self.expect_word("at")?;
                let (x, y) = self.pair()?;
                let mut r = Expr::Num(10.0);
                let mut color = None;
                let mut outline = false;
                loop {
                    if self.eat_word("radius") || self.eat_word("sized") || self.eat_word("size") {
                        r = self.additive()?;
                    } else if self.eat_word("colored") || self.eat_word("in") || self.eat_word("color") {
                        color = Some(self.color_expr()?);
                    } else if self.is_color_word() {
                        color = Some(self.color_expr()?);
                    } else if self.eat_word("outline") || self.eat_word("outlined") {
                        outline = true;
                    } else if self.eat_sym(",") {
                    } else {
                        break;
                    }
                }
                Ok(S::Draw(Draw::Circle(x, y, r, color, outline)))
            }
            "line" => {
                self.expect_word("from")?;
                let (x1, y1) = self.pair()?;
                self.expect_word("to")?;
                let (x2, y2) = self.pair()?;
                let mut color = None;
                let mut th = None;
                loop {
                    if self.eat_word("thickness") || self.eat_word("width") {
                        th = Some(self.additive()?);
                    } else if self.eat_word("colored") || self.eat_word("in") || self.eat_word("color") {
                        color = Some(self.color_expr()?);
                    } else if self.is_color_word() {
                        color = Some(self.color_expr()?);
                    } else if self.eat_sym(",") {
                    } else {
                        break;
                    }
                }
                Ok(S::Draw(Draw::Line(x1, y1, x2, y2, color, th)))
            }
            "image" | "picture" => {
                let img = self.additive()?;
                self.expect_word("at")?;
                let (x, y) = self.pair()?;
                let size = if self.eat_word("sized") || self.eat_word("size") { Some(self.by_pair()?) } else { None };
                Ok(S::Draw(Draw::Image(img, x, y, size)))
            }
            other => self.err(format!("I can't draw '{}'. You can draw text, a box, a circle, a line or an image.", other)),
        }
    }

    fn style(&mut self) -> PResult<Style> {
        let mut st = Style::default();
        loop {
            if self.at_line_end() || self.is_word("when") || self.is_word("bound") {
                break;
            }
            if self.eat_sym(",") || self.eat_word("and") {
                continue;
            }
            if self.eat_word("in") || self.eat_word("colored") || self.eat_word("color") {
                if self.eat_word("bold") {
                    st.bold = true;
                    continue;
                }
                if self.eat_word("italic") {
                    st.italic = true;
                    continue;
                }
                st.color = Some(self.color_expr()?);
            } else if self.is_color_word() {
                st.color = Some(self.color_expr()?);
            } else if self.eat_word("size") || self.eat_word("sized") {
                st.size = Some(self.additive()?);
            } else if self.eat_word("bold") {
                st.bold = true;
            } else if self.eat_word("italic") {
                st.italic = true;
            } else if self.eat_word("small") {
                st.small = true;
            } else if self.eat_any(&["large", "big"]).is_some() {
                st.large = true;
            } else if self.eat_word("placeholder") || self.eat_word("hint") {
                st.placeholder = Some(self.additive()?);
            } else if self.eat_word("width") || self.eat_word("wide") {
                st.width = Some(self.additive()?);
            } else if self.eat_word("background") || self.eat_word("on") {
                st.background = Some(self.color_expr()?);
            } else if self.eat_word("crossed") {
                self.eat_word("out");
                self.expect_word("when")?;
                st.strike_when = Some(self.expr()?);
            } else {
                return self.err(format!("I don't understand the style {}. Try: in bold, size 20, colored blue", self.describe()));
            }
        }
        Ok(st)
    }

    fn is_color_word(&self) -> bool {
        match self.peek_word() {
            Some(w) if COLORS.contains(&w) => true,
            Some("light") | Some("dark") => matches!(self.word_at(1), Some(w) if COLORS.contains(&w)),
            _ => false,
        }
    }

    fn color_expr(&mut self) -> PResult<Expr> {
        if self.is_color_word() {
            let mut s = String::new();
            if let Some(m) = self.eat_any(&["light", "dark"]) {
                s.push_str(&m);
                s.push(' ');
            }
            s.push_str(&self.name_any()?);
            return Ok(Expr::Str(s));
        }
        self.additive()
    }

    fn pair(&mut self) -> PResult<(Expr, Expr)> {
        let x = self.additive()?;
        if !self.eat_sym(",") && !self.eat_word("and") {
            return self.err("I expected two numbers here, like: 100, 200");
        }
        let y = self.additive()?;
        Ok((x, y))
    }

    fn triple(&mut self) -> PResult<[Expr; 3]> {
        let x = self.additive()?;
        if !self.eat_sym(",") {
            return self.err("I expected three numbers here, like: 0, 5, -10");
        }
        let y = self.additive()?;
        if !self.eat_sym(",") {
            return self.err("I expected three numbers here, like: 0, 5, -10");
        }
        let z = self.additive()?;
        Ok([x, y, z])
    }

    fn by_pair(&mut self) -> PResult<(Expr, Expr)> {
        let a = self.multiplicative_no_by()?;
        if !self.eat_word("by") && !self.eat_word("x") && !self.eat_sym(",") {
            return self.err("I expected 'by' here, like: sized 40 by 40");
        }
        let b = self.multiplicative_no_by()?;
        Ok((a, b))
    }

    fn multiplicative_no_by(&mut self) -> PResult<Expr> {
        self.additive()
    }

    fn name_any(&mut self) -> PResult<String> {
        match self.advance() {
            T::Word(w) => Ok(w),
            T::Str(s) => Ok(s),
            _ => {
                self.pos -= 1;
                self.err(format!("I expected a word here, but found {}", self.describe()))
            }
        }
    }

    fn target(&mut self) -> PResult<Expr> {
        let line = self.line();
        let n = self.name()?;
        let mut e = Expr::Var(n);
        loop {
            if matches!(self.peek(), T::Possessive) {
                self.advance();
                e = Expr::Prop(Box::new(e), self.name_any()?);
            } else if self.is_sym(".") && matches!(self.peek_at(1), T::Word(_)) {
                self.advance();
                e = Expr::Prop(Box::new(e), self.name_any()?);
            } else if self.is_sym("[") {
                self.advance();
                let i = self.expr()?;
                self.expect_sym("]")?;
                e = Expr::Index(Box::new(e), Box::new(i));
            } else {
                break;
            }
        }
        let _ = line;
        Ok(e)
    }

    // ---------- expressions ----------
    pub fn expr(&mut self) -> PResult<Expr> {
        self.or_expr()
    }

    fn or_expr(&mut self) -> PResult<Expr> {
        let mut l = self.and_expr()?;
        while self.eat_word("or") {
            let r = self.and_expr()?;
            l = Expr::Binary(Op::Or, Box::new(l), Box::new(r));
        }
        Ok(l)
    }

    fn and_expr(&mut self) -> PResult<Expr> {
        let mut l = self.not_expr()?;
        while self.is_word("and") && !matches!(self.word_at(1), Some("store") | Some("save") | Some("put") | Some("keep")) {
            self.advance();
            let r = self.not_expr()?;
            l = Expr::Binary(Op::And, Box::new(l), Box::new(r));
        }
        Ok(l)
    }

    fn not_expr(&mut self) -> PResult<Expr> {
        if self.eat_word("not") {
            let e = self.not_expr()?;
            return Ok(Expr::Not(Box::new(e)));
        }
        self.comparison()
    }

    fn comparison(&mut self) -> PResult<Expr> {
        let l = self.additive()?;
        let bin = |op, l: Expr, r: Expr| Expr::Binary(op, Box::new(l), Box::new(r));
        if let T::Sym(s) = self.peek().clone() {
            let op = match s.as_str() {
                "==" | "=" => Some(Op::Eq),
                "!=" => Some(Op::Ne),
                "<" => Some(Op::Lt),
                ">" => Some(Op::Gt),
                "<=" => Some(Op::Le),
                ">=" => Some(Op::Ge),
                _ => None,
            };
            if let Some(op) = op {
                self.advance();
                let r = self.additive()?;
                return Ok(bin(op, l, r));
            }
        }
        match self.peek_word() {
            Some("is") | Some("are") | Some("was") => {
                self.advance();
                let neg = self.eat_word("not");
                let e = self.is_rest(l)?;
                Ok(if neg { Expr::Not(Box::new(e)) } else { e })
            }
            Some("contains") | Some("has") | Some("includes") => {
                self.advance();
                let r = self.additive()?;
                Ok(bin(Op::Contains, l, r))
            }
            Some("does") => {
                self.advance();
                let neg = self.eat_word("not");
                let e = match self.eat_any(&["contain", "have", "include", "start", "end", "touch"]) {
                    Some(v) if v == "start" => {
                        self.expect_word("with")?;
                        bin(Op::StartsWith, l, self.additive()?)
                    }
                    Some(v) if v == "end" => {
                        self.expect_word("with")?;
                        bin(Op::EndsWith, l, self.additive()?)
                    }
                    Some(v) if v == "touch" => bin(Op::Touches, l, self.additive()?),
                    Some(_) => bin(Op::Contains, l, self.additive()?),
                    None => return self.err("I expected 'contain' here, like: if list does not contain 5"),
                };
                Ok(if neg { Expr::Not(Box::new(e)) } else { e })
            }
            Some("starts") => {
                self.advance();
                self.expect_word("with")?;
                Ok(bin(Op::StartsWith, l, self.additive()?))
            }
            Some("ends") => {
                self.advance();
                self.expect_word("with")?;
                Ok(bin(Op::EndsWith, l, self.additive()?))
            }
            Some("touches") | Some("hits") | Some("overlaps") => {
                self.advance();
                Ok(bin(Op::Touches, l, self.additive()?))
            }
            _ => Ok(l),
        }
    }

    fn is_rest(&mut self, l: Expr) -> PResult<Expr> {
        let bin = |op, l: Expr, r: Expr| Expr::Binary(op, Box::new(l), Box::new(r));
        if let Some(w) = self.peek_word().map(|s| s.to_string()) {
            match w.as_str() {
                "greater" | "more" | "bigger" | "larger" | "higher" | "over" | "above" if !(w == "above" && self.word_at(1) == Some("window")) => {
                    self.advance();
                    self.eat_word("than");
                    if self.eat_word("or") {
                        self.expect_word("equal")?;
                        self.eat_word("to");
                        return Ok(bin(Op::Ge, l, self.additive()?));
                    }
                    return Ok(bin(Op::Gt, l, self.additive()?));
                }
                "less" | "smaller" | "fewer" | "lower" | "under" | "below" if !(w == "below" && self.word_at(1) == Some("window")) => {
                    self.advance();
                    self.eat_word("than");
                    if self.eat_word("or") {
                        self.expect_word("equal")?;
                        self.eat_word("to");
                        return Ok(bin(Op::Le, l, self.additive()?));
                    }
                    return Ok(bin(Op::Lt, l, self.additive()?));
                }
                "at" => {
                    self.advance();
                    if self.eat_word("least") {
                        return Ok(bin(Op::Ge, l, self.additive()?));
                    }
                    if self.eat_word("most") {
                        return Ok(bin(Op::Le, l, self.additive()?));
                    }
                    return self.err("I expected 'at least' or 'at most' here");
                }
                "equal" | "same" => {
                    self.advance();
                    self.eat_any(&["to", "as"]);
                    return Ok(bin(Op::Eq, l, self.additive()?));
                }
                "empty" | "blank" => {
                    self.advance();
                    return Ok(Expr::Is(Box::new(l), Check::Empty));
                }
                "even" => {
                    self.advance();
                    return Ok(Expr::Is(Box::new(l), Check::Even));
                }
                "odd" => {
                    self.advance();
                    return Ok(Expr::Is(Box::new(l), Check::Odd));
                }
                "nothing" | "missing" => {
                    self.advance();
                    return Ok(Expr::Is(Box::new(l), Check::Nothing));
                }
                "in" | "inside" if !(w == "inside" && self.word_at(1) == Some("window")) => {
                    self.advance();
                    return Ok(bin(Op::In, l, self.additive()?));
                }
                "between" => {
                    self.advance();
                    let a = self.additive()?;
                    self.expect_word("and")?;
                    let b = self.additive()?;
                    return Ok(Expr::Between(Box::new(l), Box::new(a), Box::new(b)));
                }
                "below" | "above" => {
                    self.advance();
                    self.eat_word("window");
                    return Ok(Expr::Is(Box::new(l), if w == "below" { Check::Below } else { Check::Above }));
                }
                "off" | "outside" => {
                    self.advance();
                    self.eat_any(&["screen", "window"]);
                    return Ok(Expr::Is(Box::new(l), Check::OffScreen));
                }
                "touching" => {
                    self.advance();
                    return Ok(bin(Op::Touches, l, self.additive()?));
                }
                "a" | "an" => {
                    if let Some(t) = self.word_at(1) {
                        if ["number", "text", "list", "map", "thing", "sprite", "yes", "function"].contains(&t) {
                            let t = t.to_string();
                            self.advance();
                            self.advance();
                            return Ok(Expr::Is(Box::new(l), Check::Type(t)));
                        }
                    }
                }
                _ => {}
            }
        }
        let r = self.additive()?;
        Ok(bin(Op::Eq, l, r))
    }

    pub fn additive(&mut self) -> PResult<Expr> {
        let mut l = self.multiplicative()?;
        loop {
            let op = if self.eat_sym("+") || self.eat_word("plus") {
                Op::Add
            } else if self.eat_sym("-") || self.eat_word("minus") {
                Op::Sub
            } else {
                break;
            };
            let r = self.multiplicative()?;
            l = Expr::Binary(op, Box::new(l), Box::new(r));
        }
        Ok(l)
    }

    fn starts_expr_at(&self, n: usize) -> bool {
        match self.peek_at(n) {
            T::Num(_) | T::Str(_) => true,
            T::Sym(s) => s == "(" || s == "[" || s == "-",
            T::Word(w) => !RESERVED.contains(&w.as_str()),
            _ => false,
        }
    }

    fn multiplicative(&mut self) -> PResult<Expr> {
        let mut l = self.unary()?;
        loop {
            let op = if self.eat_sym("*") {
                Op::Mul
            } else if self.is_word("times") && self.starts_expr_at(1) {
                self.advance();
                Op::Mul
            } else if self.eat_sym("/") {
                Op::Div
            } else if self.is_word("divided") {
                self.advance();
                self.expect_word("by")?;
                Op::Div
            } else if self.eat_sym("%") || self.eat_word("mod") || self.eat_word("modulo") {
                Op::Mod
            } else if self.is_word("to") && self.word_at(1) == Some("power") {
                self.advance();
                self.advance();
                self.eat_word("of");
                Op::Pow
            } else {
                break;
            };
            let r = self.unary()?;
            l = Expr::Binary(op, Box::new(l), Box::new(r));
        }
        Ok(l)
    }

    fn unary(&mut self) -> PResult<Expr> {
        if self.eat_sym("-") {
            let e = self.unary()?;
            return Ok(Expr::Neg(Box::new(e)));
        }
        let mut e = self.primary()?;
        loop {
            if matches!(self.peek(), T::Possessive) {
                self.advance();
                e = Expr::Prop(Box::new(e), self.name_any()?);
            } else if self.is_sym(".") && matches!(self.peek_at(1), T::Word(_)) {
                self.advance();
                e = Expr::Prop(Box::new(e), self.name_any()?);
            } else if self.is_sym("[") {
                self.advance();
                let i = self.expr()?;
                self.expect_sym("]")?;
                e = Expr::Index(Box::new(e), Box::new(i));
            } else if self.is_word("as") && matches!(self.word_at(1), Some("text") | Some("number") | Some("json")) {
                self.advance();
                let k = self.name_any()?;
                e = Expr::Call(k, vec![e]);
            } else {
                break;
            }
        }
        Ok(e)
    }

    fn call_args(&mut self) -> PResult<Vec<Expr>> {
        self.expect_sym("(")?;
        let mut args = Vec::new();
        if !self.is_sym(")") {
            args.push(self.expr()?);
            while self.eat_sym(",") {
                args.push(self.expr()?);
            }
        }
        self.expect_sym(")")?;
        Ok(args)
    }

    fn primary(&mut self) -> PResult<Expr> {
        let line = self.line();
        match self.peek().clone() {
            T::Num(n) => {
                self.advance();
                Ok(Expr::Num(n))
            }
            T::Str(s) => {
                self.advance();
                self.interp_string(&s, line)
            }
            T::Sym(s) if s == "(" => {
                self.advance();
                let e = self.expr()?;
                self.expect_sym(")")?;
                Ok(e)
            }
            T::Sym(s) if s == "[" => {
                self.advance();
                let mut items = Vec::new();
                while !self.is_sym("]") {
                    items.push(self.expr()?);
                    if !self.eat_sym(",") {
                        break;
                    }
                }
                self.expect_sym("]")?;
                Ok(Expr::List(items))
            }
            T::Sym(s) if s == "{" => {
                self.advance();
                let mut items = Vec::new();
                while !self.is_sym("}") {
                    let k = match self.advance() {
                        T::Word(k) => k,
                        T::Str(k) => k,
                        _ => return self.err("I expected a key name here, like {name: \"Sam\"}"),
                    };
                    if !self.eat_sym(":") && !self.eat_sym("=") && !self.eat_word("is") {
                        return self.err("I expected ':' after the key name");
                    }
                    items.push((k, self.expr()?));
                    if !self.eat_sym(",") {
                        break;
                    }
                }
                self.expect_sym("}")?;
                Ok(Expr::Map(items))
            }
            T::Word(w) => self.word_primary(w),
            _ => self.err(format!("I expected a value here, but found {}", self.describe())),
        }
    }

    fn word_primary(&mut self, w: String) -> PResult<Expr> {
        match w.as_str() {
            "yes" | "true" | "on" => {
                self.advance();
                return Ok(Expr::Bool(true));
            }
            "no" | "false" | "off" => {
                self.advance();
                return Ok(Expr::Bool(false));
            }
            "nothing" | "none" | "null" => {
                self.advance();
                return Ok(Expr::Nothing);
            }
            "a" | "an" => {
                // "a random number", "an empty list"
                if matches!(self.word_at(1), Some("random") | Some("empty") | Some("list") | Some("new")) {
                    self.advance();
                    return self.primary();
                }
            }
            "empty" if matches!(self.word_at(1), Some("list") | Some("map") | Some("text")) => {
                self.advance();
                let k = self.name_any()?;
                return Ok(match k.as_str() {
                    "list" => Expr::List(vec![]),
                    "map" => Expr::Map(vec![]),
                    _ => Expr::Str(String::new()),
                });
            }
            "list" if matches!(self.word_at(1), Some("of") | Some("with")) => {
                self.advance();
                self.advance();
                let mut items = vec![self.additive()?];
                while self.eat_sym(",") {
                    items.push(self.additive()?);
                }
                return Ok(Expr::List(items));
            }
            "random" => {
                self.advance();
                if self.eat_any(&["number", "integer", "whole"]).is_some() {
                    self.eat_word("number");
                    if self.eat_word("from") {
                        let a = self.additive()?;
                        if !self.eat_word("to") && !self.eat_word("and") {
                            return self.err("I expected 'to' here, like: random number from 1 to 6");
                        }
                        let b = self.additive()?;
                        return Ok(Expr::RandomNum(Box::new(a), Box::new(b)));
                    }
                    if self.eat_word("between") {
                        let a = self.additive()?;
                        self.expect_word("and")?;
                        let b = self.additive()?;
                        return Ok(Expr::RandomNum(Box::new(a), Box::new(b)));
                    }
                    return Ok(Expr::Call("random".into(), vec![]));
                }
                if self.eat_any(&["item", "one", "element", "choice"]).is_some() {
                    self.eat_any(&["from", "of", "in"]);
                    return Ok(Expr::RandomItem(Box::new(self.unary()?)));
                }
                if self.is_sym("(") {
                    let args = self.call_args()?;
                    return Ok(Expr::Call("random".into(), args));
                }
                return Ok(Expr::Call("random".into(), vec![]));
            }
            "item" | "element" if matches!(self.peek_at(1), T::Num(_) | T::Word(_) | T::Sym(_)) && self.word_at(1) != Some("of") => {
                self.advance();
                let i = self.additive()?;
                if !self.eat_word("of") && !self.eat_word("in") && !self.eat_word("from") {
                    return self.err("I expected 'of' here, like: item 2 of fruits");
                }
                let l = self.unary()?;
                return Ok(Expr::Index(Box::new(l), Box::new(i)));
            }
            "everything" | "rows" | "all" if matches!(self.word_at(1), Some("in") | Some("from") | Some("of")) => {
                self.advance();
                self.advance();
                let db = self.unary()?;
                self.expect_word("table")?;
                let t = self.additive()?;
                return Ok(Expr::DbAll(Box::new(db), Box::new(t)));
            }
            "fetch" | "download" if self.starts_expr_at(1) && !matches!(self.peek_at(1), T::Sym(s) if s == "(") && self.word_at(1) != Some("of") => {
                self.advance();
                let url = self.additive()?;
                return Ok(Expr::Call(w.clone(), vec![url]));
            }
            "split" => {
                self.advance();
                let a = self.additive()?;
                let sep = if self.eat_word("by") || self.eat_word("on") || self.eat_word("at") { self.additive()? } else { Expr::Str(" ".into()) };
                return Ok(Expr::Call("split".into(), vec![a, sep]));
            }
            "join" if !matches!(self.peek_at(1), T::Sym(s) if s == "(") => {
                self.advance();
                let a = self.additive()?;
                let sep = if self.eat_word("with") || self.eat_word("by") { self.additive()? } else { Expr::Str(", ".into()) };
                return Ok(Expr::Call("join".into(), vec![a, sep]));
            }
            "mouse" => {
                self.advance();
                if self.eat_word("x") {
                    return Ok(Expr::Call("mouse_x".into(), vec![]));
                }
                if self.eat_word("y") {
                    return Ok(Expr::Call("mouse_y".into(), vec![]));
                }
                self.eat_any(&["is", "button"]);
                self.eat_word("is");
                let m = self.input_mode()?;
                return Ok(Expr::Mouse(m));
            }
            "window" if matches!(self.word_at(1), Some("width") | Some("height")) => {
                self.advance();
                let k = self.name_any()?;
                return Ok(Expr::Call(format!("window_{}", k), vec![]));
            }
            "key" if matches!(self.peek_at(1), T::Str(_)) => {
                self.advance();
                let k = match self.advance() {
                    T::Str(s) => s.to_lowercase(),
                    _ => unreachable!(),
                };
                self.expect_word("is")?;
                let m = self.input_mode()?;
                return Ok(Expr::Key(k, m));
            }
            "frame" if self.word_at(1) == Some("time") => {
                self.advance();
                self.advance();
                return Ok(Expr::Call("frame_time".into(), vec![]));
            }
            "current" if matches!(self.word_at(1), Some("time") | Some("date")) => {
                self.advance();
                let k = self.name_any()?;
                return Ok(Expr::Call(if k == "time" { "now".into() } else { "date".into() }, vec![]));
            }
            "fn" | "function" if matches!(self.peek_at(1), T::Word(_) | T::Sym(_)) => {
                // fn x => x * 2   or   function with x: ...
                self.advance();
                self.eat_word("with");
                let mut params = Vec::new();
                while let Some(p) = self.peek_word() {
                    if RESERVED.contains(&p) {
                        break;
                    }
                    params.push(Rc::from(p));
                    self.advance();
                    self.eat_sym(",");
                }
                if !self.eat_sym("=>") && !self.eat_sym(":") && !self.eat_word("gives") {
                    return self.err("I expected '=>' here, like: fn x => x * 2");
                }
                let line = self.line();
                let e = self.expr()?;
                return Ok(Expr::Lambda(Rc::new(FuncDef {
                    name: "fn".into(),
                    params,
                    body: vec![Stmt { line, kind: S::Return(Some(e)) }],
                })));
            }
            _ => {}
        }
        // KEY key is held
        if self.word_at(1) == Some("key") && self.word_at(2) == Some("is") {
            self.advance();
            self.advance();
            self.advance();
            let m = self.input_mode()?;
            return Ok(Expr::Key(w, m));
        }
        if RESERVED.contains(&w.as_str()) {
            return self.err(format!("I expected a value here, but found the word '{}'", w));
        }
        self.advance();
        if self.is_sym("(") {
            let args = self.call_args()?;
            return Ok(Expr::Call(w, args));
        }
        let is_fn = self.funcs.contains(&w) || BUILTINS.contains(&w.as_str());
        if is_fn && self.is_word("of") && self.starts_expr_at(1) {
            self.advance();
            let arg = self.unary()?;
            return Ok(Expr::Call(w, vec![arg]));
        }
        if self.funcs.contains(&w) && self.starts_expr_at(0) && !matches!(self.peek(), T::Sym(s) if s == "-") {
            let mut args = vec![self.additive()?];
            while self.is_sym(",") && self.starts_expr_at(1) {
                self.advance();
                args.push(self.additive()?);
            }
            return Ok(Expr::Call(w, args));
        }
        Ok(Expr::Var(w))
    }

    fn input_mode(&mut self) -> PResult<InputMode> {
        match self.eat_any(&["held", "down", "pressed", "clicked", "tapped", "released", "up"]) {
            Some(m) => Ok(match m.as_str() {
                "held" | "down" => InputMode::Held,
                "released" | "up" => InputMode::Released,
                _ => InputMode::Pressed,
            }),
            None => self.err("I expected 'held', 'pressed' or 'released' here"),
        }
    }

    fn interp_string(&mut self, s: &str, line: usize) -> PResult<Expr> {
        if !s.contains('{') && !s.contains('}') {
            return Ok(Expr::Str(s.to_string()));
        }
        let chars: Vec<char> = s.chars().collect();
        let mut parts = Vec::new();
        let mut buf = String::new();
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            if c == '{' && i + 1 < chars.len() && chars[i + 1] == '{' {
                buf.push('{');
                i += 2;
                continue;
            }
            if c == '}' && i + 1 < chars.len() && chars[i + 1] == '}' {
                buf.push('}');
                i += 2;
                continue;
            }
            if c == '{' {
                let mut depth = 1;
                let mut j = i + 1;
                while j < chars.len() {
                    if chars[j] == '{' {
                        depth += 1;
                    }
                    if chars[j] == '}' {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    j += 1;
                }
                if j >= chars.len() {
                    return Err((line, "This text has a '{' without a matching '}'".into()));
                }
                let inner: String = chars[i + 1..j].iter().collect();
                if !buf.is_empty() {
                    parts.push(Expr::Str(std::mem::take(&mut buf)));
                }
                let mut toks = lex(&inner).map_err(|(_, m)| (line, m))?;
                for t in toks.iter_mut() {
                    t.line = line;
                }
                let mut sub = Parser { toks, pos: 0, funcs: self.funcs.clone(), open: Vec::new() };
                let e = sub.expr()?;
                sub.skip_newlines();
                if !sub.at_eof() {
                    return Err((line, format!("I couldn't understand {{{}}} inside this text. To write a real curly brace, use \\{{ and \\}}", inner)));
                }
                parts.push(Expr::Call("text".into(), vec![e]));
                i = j + 1;
                continue;
            }
            buf.push(c);
            i += 1;
        }
        if !buf.is_empty() {
            parts.push(Expr::Str(buf));
        }
        Ok(Expr::Interp(parts))
    }
}

trait BoolExt {
    fn is_some_and_true(self) -> bool;
}
impl BoolExt for bool {
    fn is_some_and_true(self) -> bool {
        self
    }
}

pub fn suggest<'a>(w: &str, options: &[&'a str]) -> Option<&'a str> {
    let mut best: Option<(&str, usize)> = None;
    for o in options {
        let d = levenshtein(w, o);
        if d <= 2 && d < w.len().max(1) && best.map_or(true, |(_, bd)| d < bd) {
            best = Some((o, d));
        }
    }
    best.map(|(o, _)| o)
}

pub fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut prev2: Vec<usize> = prev.clone();
    for i in 1..=a.len() {
        let mut cur = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                cur[j] = cur[j].min(prev2[j - 2] + 1);
            }
        }
        prev2 = prev;
        prev = cur;
    }
    prev[b.len()]
}
