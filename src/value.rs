// Plain values.
use crate::ast::FuncDef;
use indexmap::IndexMap;
use std::cell::RefCell;
use std::fmt::Write;
use std::rc::Rc;

pub type List = Rc<RefCell<Vec<Value>>>;
pub type Map = Rc<RefCell<IndexMap<String, Value>>>;

#[derive(Clone)]
pub enum Value {
    Nothing,
    Bool(bool),
    Num(f64),
    Text(Rc<str>),
    List(List),
    Map(Map),
    Func(Rc<FuncDef>),
    Closure(Rc<FuncDef>, Rc<std::collections::HashMap<String, Value>>),
}

impl Value {
    pub fn text(s: impl Into<String>) -> Value {
        Value::Text(Rc::from(s.into().as_str()))
    }
    pub fn list(v: Vec<Value>) -> Value {
        Value::List(Rc::new(RefCell::new(v)))
    }
    pub fn map(m: IndexMap<String, Value>) -> Value {
        Value::Map(Rc::new(RefCell::new(m)))
    }
    pub fn truthy(&self) -> bool {
        match self {
            Value::Nothing => false,
            Value::Bool(b) => *b,
            Value::Num(n) => *n != 0.0,
            Value::Text(s) => !s.is_empty(),
            Value::List(l) => !l.borrow().is_empty(),
            Value::Map(m) => !m.borrow().is_empty(),
            Value::Func(_) | Value::Closure(..) => true,
        }
    }
    pub fn kind(&self) -> &'static str {
        match self {
            Value::Nothing => "nothing",
            Value::Bool(_) => "yes/no",
            Value::Num(_) => "number",
            Value::Text(_) => "text",
            Value::List(_) => "list",
            Value::Map(m) => match m.borrow().get("__kind") {
                Some(Value::Text(k)) if &**k == "sprite" => "sprite",
                Some(Value::Text(k)) if &**k == "image" => "image",
                Some(Value::Text(k)) if &**k == "sound" => "sound",
                _ => "map",
            },
            Value::Func(_) | Value::Closure(..) => "function",
        }
    }
    pub fn is_kind(&self, k: &str) -> bool {
        if let Value::Map(m) = self {
            if let Some(Value::Text(x)) = m.borrow().get("__kind") {
                return &**x == k;
            }
        }
        false
    }
    pub fn num(&self) -> Option<f64> {
        match self {
            Value::Num(n) => Some(*n),
            Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
            Value::Text(s) => s.trim().parse().ok(),
            _ => None,
        }
    }
    pub fn get(&self, key: &str) -> Value {
        if let Value::Map(m) = self {
            if let Some(v) = m.borrow().get(key) {
                return v.clone();
            }
        }
        Value::Nothing
    }
    pub fn getf(&self, key: &str) -> f64 {
        self.get(key).num().unwrap_or(0.0)
    }
    pub fn set(&self, key: &str, v: Value) {
        if let Value::Map(m) = self {
            m.borrow_mut().insert(key.to_string(), v);
        }
    }
    pub fn same(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::List(a), Value::List(b)) => Rc::ptr_eq(a, b),
            (Value::Map(a), Value::Map(b)) => Rc::ptr_eq(a, b),
            _ => self.equals(other),
        }
    }
    pub fn equals(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::Nothing, Value::Nothing) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Num(a), Value::Num(b)) => (a - b).abs() < 1e-9,
            (Value::Text(a), Value::Text(b)) => a == b,
            (Value::Num(a), Value::Text(b)) | (Value::Text(b), Value::Num(a)) => b.trim().parse::<f64>().map_or(false, |x| (x - a).abs() < 1e-9),
            (Value::List(a), Value::List(b)) => {
                if Rc::ptr_eq(a, b) {
                    return true;
                }
                let (a, b) = (a.borrow(), b.borrow());
                a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| x.equals(y))
            }
            (Value::Map(a), Value::Map(b)) => {
                if Rc::ptr_eq(a, b) {
                    return true;
                }
                let (a, b) = (a.borrow(), b.borrow());
                a.len() == b.len() && a.iter().all(|(k, v)| b.get(k).map_or(false, |w| v.equals(w)))
            }
            (Value::Func(a), Value::Func(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
    pub fn deep_copy(&self) -> Value {
        match self {
            Value::List(l) => Value::list(l.borrow().iter().map(|v| v.deep_copy()).collect()),
            Value::Map(m) => Value::map(m.borrow().iter().map(|(k, v)| (k.clone(), v.deep_copy())).collect()),
            v => v.clone(),
        }
    }
}

pub fn fmt_num(n: f64) -> String {
    if n.is_nan() {
        return "not a number".into();
    }
    if n.is_infinite() {
        return if n > 0.0 { "infinity".into() } else { "-infinity".into() };
    }
    if n.fract() == 0.0 && n.abs() < 1e15 {
        return format!("{}", n as i64);
    }
    let s = format!("{:.10}", n);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.to_string()
}

impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Value::Text(s) => write!(f, "{}", s),
            other => write!(f, "{}", repr(other, 0)),
        }
    }
}

pub fn repr(v: &Value, depth: usize) -> String {
    if depth > 8 {
        return "...".into();
    }
    match v {
        Value::Nothing => "nothing".into(),
        Value::Bool(b) => if *b { "yes" } else { "no" }.into(),
        Value::Num(n) => fmt_num(*n),
        Value::Text(s) => {
            if depth == 0 {
                s.to_string()
            } else {
                format!("\"{}\"", s)
            }
        }
        Value::List(l) => {
            let mut s = String::from("[");
            for (i, x) in l.borrow().iter().enumerate() {
                if i > 0 {
                    s.push_str(", ");
                }
                s.push_str(&repr(x, depth + 1));
            }
            s.push(']');
            s
        }
        Value::Map(m) => {
            let m = m.borrow();
            if let Some(Value::Text(k)) = m.get("__kind") {
                if &**k == "image" || &**k == "sound" {
                    return format!("<{} {}>", k, m.get("path").map(|p| p.to_string()).unwrap_or_default());
                }
            }
            let mut s = String::from("{");
            let mut first = true;
            for (k, x) in m.iter() {
                if k.starts_with("__") {
                    continue;
                }
                if !first {
                    s.push_str(", ");
                }
                first = false;
                let _ = write!(s, "{}: {}", k, repr(x, depth + 1));
            }
            s.push('}');
            s
        }
        Value::Func(f) | Value::Closure(f, _) => format!("<function {}>", f.name),
    }
}

pub fn to_json(v: &Value) -> String {
    match v {
        Value::Nothing => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Num(n) => fmt_num(*n),
        Value::Text(s) => json_str(s),
        Value::List(l) => format!("[{}]", l.borrow().iter().map(to_json).collect::<Vec<_>>().join(",")),
        Value::Map(m) => format!(
            "{{{}}}",
            m.borrow()
                .iter()
                .filter(|(k, _)| !k.starts_with("__"))
                .map(|(k, v)| format!("{}:{}", json_str(k), to_json(v)))
                .collect::<Vec<_>>()
                .join(",")
        ),
        Value::Func(_) | Value::Closure(..) => "null".into(),
    }
}

fn json_str(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\t' => o.push_str("\\t"),
            '\r' => o.push_str("\\r"),
            c if (c as u32) < 0x20 => {
                let _ = write!(o, "\\u{:04x}", c as u32);
            }
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

pub fn from_json(s: &str) -> Result<Value, String> {
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    let v = json_val(&chars, &mut i)?;
    skip_ws(&chars, &mut i);
    if i != chars.len() {
        return Err("extra text after the JSON value".into());
    }
    Ok(v)
}

fn skip_ws(c: &[char], i: &mut usize) {
    while *i < c.len() && c[*i].is_whitespace() {
        *i += 1;
    }
}

fn json_val(c: &[char], i: &mut usize) -> Result<Value, String> {
    skip_ws(c, i);
    if *i >= c.len() {
        return Err("JSON ended too early".into());
    }
    match c[*i] {
        '{' => {
            *i += 1;
            let mut m = IndexMap::new();
            skip_ws(c, i);
            if *i < c.len() && c[*i] == '}' {
                *i += 1;
                return Ok(Value::map(m));
            }
            loop {
                skip_ws(c, i);
                let k = match json_val(c, i)? {
                    Value::Text(t) => t.to_string(),
                    _ => return Err("JSON keys must be text".into()),
                };
                skip_ws(c, i);
                if *i >= c.len() || c[*i] != ':' {
                    return Err("expected ':' in JSON".into());
                }
                *i += 1;
                let v = json_val(c, i)?;
                m.insert(k, v);
                skip_ws(c, i);
                if *i < c.len() && c[*i] == ',' {
                    *i += 1;
                    continue;
                }
                if *i < c.len() && c[*i] == '}' {
                    *i += 1;
                    break;
                }
                return Err("expected ',' or '}' in JSON".into());
            }
            Ok(Value::map(m))
        }
        '[' => {
            *i += 1;
            let mut v = Vec::new();
            skip_ws(c, i);
            if *i < c.len() && c[*i] == ']' {
                *i += 1;
                return Ok(Value::list(v));
            }
            loop {
                v.push(json_val(c, i)?);
                skip_ws(c, i);
                if *i < c.len() && c[*i] == ',' {
                    *i += 1;
                    continue;
                }
                if *i < c.len() && c[*i] == ']' {
                    *i += 1;
                    break;
                }
                return Err("expected ',' or ']' in JSON".into());
            }
            Ok(Value::list(v))
        }
        '"' => {
            *i += 1;
            let mut s = String::new();
            while *i < c.len() && c[*i] != '"' {
                if c[*i] == '\\' && *i + 1 < c.len() {
                    *i += 1;
                    match c[*i] {
                        'n' => s.push('\n'),
                        't' => s.push('\t'),
                        'r' => s.push('\r'),
                        'u' if *i + 4 < c.len() => {
                            let hex: String = c[*i + 1..*i + 5].iter().collect();
                            if let Some(ch) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                                s.push(ch);
                            }
                            *i += 4;
                        }
                        x => s.push(x),
                    }
                } else {
                    s.push(c[*i]);
                }
                *i += 1;
            }
            *i += 1;
            Ok(Value::text(s))
        }
        't' if c[*i..].starts_with(&['t', 'r', 'u', 'e']) => {
            *i += 4;
            Ok(Value::Bool(true))
        }
        'f' if c[*i..].starts_with(&['f', 'a', 'l', 's', 'e']) => {
            *i += 5;
            Ok(Value::Bool(false))
        }
        'n' if c[*i..].starts_with(&['n', 'u', 'l', 'l']) => {
            *i += 4;
            Ok(Value::Nothing)
        }
        _ => {
            let start = *i;
            while *i < c.len() && (c[*i].is_ascii_digit() || "+-.eE".contains(c[*i])) {
                *i += 1;
            }
            let t: String = c[start..*i].iter().collect();
            t.parse::<f64>().map(Value::Num).map_err(|_| format!("bad JSON near '{}'", t))
        }
    }
}

/// Turn a color value ("red", "light blue", "#ff8800", [255, 0, 0]) into RGBA 0..1
pub fn color_of(v: &Value) -> Option<[f32; 4]> {
    match v {
        Value::Text(s) => parse_color(s),
        Value::List(l) => {
            let l = l.borrow();
            let n = |i: usize| l.get(i).and_then(|v| v.num()).unwrap_or(255.0) as f32 / 255.0;
            if l.len() >= 3 {
                Some([n(0), n(1), n(2), if l.len() > 3 { n(3) } else { 1.0 }])
            } else {
                None
            }
        }
        _ => None,
    }
}

pub fn parse_color(s: &str) -> Option<[f32; 4]> {
    let s = s.trim().to_lowercase();
    if let Some(h) = s.strip_prefix('#') {
        let p = |i: usize| u8::from_str_radix(h.get(i..i + 2)?, 16).ok().map(|x| x as f32 / 255.0);
        if h.len() == 6 {
            return Some([p(0)?, p(2)?, p(4)?, 1.0]);
        }
        if h.len() == 8 {
            return Some([p(0)?, p(2)?, p(4)?, p(6)?]);
        }
        if h.len() == 3 {
            let q = |i: usize| u8::from_str_radix(&h[i..i + 1].repeat(2), 16).ok().map(|x| x as f32 / 255.0);
            return Some([q(0)?, q(1)?, q(2)?, 1.0]);
        }
        return None;
    }
    let (modifier, base) = match s.split_once(' ') {
        Some((m, b)) if m == "light" || m == "dark" => (m, b.trim()),
        _ => ("", s.as_str()),
    };
    let rgb: (u8, u8, u8) = match base {
        "white" => (255, 255, 255),
        "black" => (20, 20, 24),
        "red" => (230, 57, 70),
        "green" => (46, 160, 67),
        "blue" => (52, 120, 246),
        "yellow" => (250, 204, 21),
        "orange" => (249, 115, 22),
        "purple" => (139, 92, 246),
        "pink" => (236, 72, 153),
        "gray" | "grey" => (128, 128, 128),
        "brown" => (140, 90, 50),
        "cyan" => (34, 211, 238),
        "magenta" => (217, 70, 239),
        "teal" => (20, 184, 166),
        "gold" => (234, 179, 8),
        "silver" => (192, 192, 200),
        "navy" => (30, 41, 99),
        "lime" => (132, 204, 22),
        "maroon" => (128, 20, 40),
        "violet" => (167, 139, 250),
        "sky" => (56, 189, 248),
        "transparent" => return Some([0.0, 0.0, 0.0, 0.0]),
        _ => return None,
    };
    let mut c = [rgb.0 as f32 / 255.0, rgb.1 as f32 / 255.0, rgb.2 as f32 / 255.0, 1.0];
    match modifier {
        "light" => {
            for x in c.iter_mut().take(3) {
                *x = *x + (1.0 - *x) * 0.6;
            }
        }
        "dark" => {
            for x in c.iter_mut().take(3) {
                *x *= 0.45;
            }
        }
        _ => {}
    }
    Some(c)
}
