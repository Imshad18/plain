// Plain web: requests to other servers, and running your own server.
use crate::ast::Stmt;
use crate::interp::{Flow, Interp, R};
use crate::value::*;
use indexmap::IndexMap;
#[cfg(feature = "desktop")]
use std::collections::HashMap;
#[cfg(feature = "desktop")]
use std::io::Read;
use std::rc::Rc;
#[cfg(feature = "desktop")]
use std::time::Duration;

pub struct Route {
    pub method: Option<String>,
    pub pattern: String,
    pub body: Rc<Vec<Stmt>>,
}

pub struct Reply {
    pub status: u16,
    pub content_type: String,
    pub body: Vec<u8>,
}

#[derive(Default)]
pub struct WebState {
    pub routes: Vec<Route>,
    pub static_dirs: Vec<std::path::PathBuf>,
    pub reply: Option<Reply>,
}

#[cfg(feature = "desktop")]
fn agent_for(url: &str, secs: u64) -> ureq::Agent {
    let host = url.split("://").nth(1).unwrap_or("").split(['/', ':', '?']).next().unwrap_or("").to_lowercase();
    let no_proxy = std::env::var("NO_PROXY").or_else(|_| std::env::var("no_proxy")).unwrap_or_default();
    let local = host == "localhost" || host.starts_with("127.") || host == "0.0.0.0" || host == "[::1]"
        || no_proxy.split(',').map(|s| s.trim().trim_start_matches('.')).any(|n| !n.is_empty() && (host == n || host.ends_with(&format!(".{}", n))));
    ureq::AgentBuilder::new().timeout(Duration::from_secs(secs)).try_proxy_from_env(!local).build()
}

#[cfg(feature = "desktop")]
pub fn agent(url: &str) -> ureq::Agent {
    agent_for(url, 60)
}

fn parse_body(text: String, content_type: &str) -> Value {
    let t = text.trim_start();
    if content_type.contains("json") || t.starts_with('{') || t.starts_with('[') {
        if let Ok(v) = from_json(&text) {
            return v;
        }
    }
    Value::text(text)
}

/// fetch(url), fetch(url, {method: "POST", body: ..., headers: {...}})
#[cfg(feature = "desktop")]
pub fn fetch(it: &mut Interp, url: &str, method: &str, body: Option<&Value>, headers: Option<&Value>) -> R<Value> {
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return it.fail(format!("\"{}\" isn't a web address. It should start with https://", url));
    }
    let agent = agent_for(url, 30);
    let mut req = agent.request(&method.to_uppercase(), url).set("User-Agent", "Plain/0.2");
    if let Some(Value::Map(h)) = headers {
        for (k, v) in h.borrow().iter() {
            req = req.set(k, &v.to_string());
        }
    }
    let result = match body {
        Some(b @ (Value::Map(_) | Value::List(_))) => req.set("Content-Type", "application/json").send_string(&to_json(b)),
        Some(Value::Nothing) | None => req.call(),
        Some(other) => req.send_string(&other.to_string()),
    };
    let resp = match result {
        Ok(r) => r,
        Err(ureq::Error::Status(code, r)) => {
            let text = r.into_string().unwrap_or_default();
            let short: String = text.chars().take(200).collect();
            return it.fail(format!("The server at {} answered with error {}: {}", url, code, short.trim()));
        }
        Err(e) => return it.fail(format!("I couldn't reach {}: {}", url, e)),
    };
    let ct = resp.content_type().to_string();
    let mut text = String::new();
    if let Err(e) = resp.into_reader().take(64 * 1024 * 1024).read_to_string(&mut text) {
        return it.fail(format!("I couldn't read the answer from {}: {}", url, e));
    }
    Ok(parse_body(text, &ct))
}

/// download(url, file)
#[cfg(feature = "desktop")]
pub fn download(it: &mut Interp, url: &str, file: &str) -> R<Value> {
    let agent = agent_for(url, 120);
    match agent.get(url).call() {
        Ok(r) => {
            let mut bytes = Vec::new();
            if let Err(e) = r.into_reader().take(512 * 1024 * 1024).read_to_end(&mut bytes) {
                return it.fail(format!("The download from {} stopped: {}", url, e));
            }
            let p = it.path(file);
            std::fs::write(&p, &bytes).or_else(|e| it.fail(format!("I couldn't save \"{}\": {}", file, e)))?;
            Ok(Value::Num(bytes.len() as f64))
        }
        Err(e) => it.fail(format!("I couldn't download {}: {}", url, e)),
    }
}

impl Interp {
    pub fn make_reply(&mut self, v: Value, kind: Option<&str>, status: Option<u16>, is_error: bool, is_file: bool) -> R<()> {
        let mut status = status.unwrap_or(if is_error { 400 } else { 200 });
        let (ct, body): (String, Vec<u8>) = if is_file {
            let p = self.path(&v.to_string());
            match std::fs::read(&p) {
                Ok(b) => (mime_for(&p.to_string_lossy()).to_string(), b),
                Err(_) => {
                    status = 404;
                    ("text/plain; charset=utf-8".into(), format!("Not found: {}", v).into_bytes())
                }
            }
        } else if is_error {
            let mut m = IndexMap::new();
            m.insert("error".to_string(), v.clone());
            ("application/json".into(), to_json(&Value::map(m)).into_bytes())
        } else {
            match (kind, &v) {
                (Some("html"), _) => ("text/html; charset=utf-8".into(), v.to_string().into_bytes()),
                (Some("text"), _) => ("text/plain; charset=utf-8".into(), v.to_string().into_bytes()),
                (Some("json"), _) | (_, Value::Map(_)) | (_, Value::List(_)) | (_, Value::Num(_)) | (_, Value::Bool(_)) | (_, Value::Nothing) => {
                    ("application/json".into(), to_json(&v).into_bytes())
                }
                (_, Value::Text(t)) if t.trim_start().starts_with('<') => ("text/html; charset=utf-8".into(), t.as_bytes().to_vec()),
                _ => ("text/plain; charset=utf-8".into(), v.to_string().into_bytes()),
            }
        };
        self.web.reply = Some(Reply { status, content_type: ct, body });
        Err(Flow::Return(Value::Nothing))
    }
}

fn mime_for(p: &str) -> &'static str {
    let ext = p.rsplit('.').next().unwrap_or("").to_lowercase();
    match ext.as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" => "application/javascript; charset=utf-8",
        "json" => "application/json",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "txt" | "plain" => "text/plain; charset=utf-8",
        "wav" => "audio/wav",
        "mp3" => "audio/mpeg",
        "woff2" => "font/woff2",
        "wasm" => "application/wasm",
        "md" => "text/markdown; charset=utf-8",
        "webp" => "image/webp",
        _ => "application/octet-stream",
    }
}

#[cfg(feature = "desktop")]
fn url_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() => {
                if let Ok(x) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                    out.push(x);
                    i += 2;
                } else {
                    out.push(b'%');
                }
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

#[cfg(feature = "desktop")]
fn match_route(pattern: &str, path: &str) -> Option<HashMap<String, String>> {
    let pp: Vec<&str> = pattern.trim_matches('/').split('/').filter(|s| !s.is_empty()).collect();
    let xp: Vec<&str> = path.trim_matches('/').split('/').filter(|s| !s.is_empty()).collect();
    let wildcard = pp.last() == Some(&"*");
    if (!wildcard && pp.len() != xp.len()) || (wildcard && xp.len() < pp.len() - 1) {
        return None;
    }
    let mut params = HashMap::new();
    for (i, seg) in pp.iter().enumerate() {
        if *seg == "*" {
            params.insert("rest".to_string(), xp[i..].join("/"));
            break;
        }
        let x = xp.get(i)?;
        if seg.starts_with('{') && seg.ends_with('}') {
            params.insert(seg[1..seg.len() - 1].to_string(), url_decode(x));
        } else if seg.starts_with(':') {
            params.insert(seg[1..].to_string(), url_decode(x));
        } else if !seg.eq_ignore_ascii_case(x) {
            return None;
        }
    }
    Some(params)
}

#[cfg(feature = "desktop")]
pub fn run_server(mut it: Interp, port: u16) -> i32 {
    let server = match tiny_http::Server::http(("0.0.0.0", port)) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("I couldn't start the server on port {}: {}", port, e);
            return 1;
        }
    };
    println!("Plain server running at http://localhost:{}", port);
    println!("Press Ctrl+C to stop.");
    let max: Option<usize> = std::env::var("PLAIN_SERVER_MAX_REQUESTS").ok().and_then(|s| s.parse().ok());
    let mut handled = 0usize;
    for mut req in server.incoming_requests() {
        let method = req.method().as_str().to_uppercase();
        let full = req.url().to_string();
        let (path, query) = match full.split_once('?') {
            Some((p, q)) => (p.to_string(), q.to_string()),
            None => (full.clone(), String::new()),
        };
        let mut body_text = String::new();
        let _ = req.as_reader().take(32 * 1024 * 1024).read_to_string(&mut body_text);
        let ct = req
            .headers()
            .iter()
            .find(|h| h.field.equiv("Content-Type"))
            .map(|h| h.value.as_str().to_string())
            .unwrap_or_default();

        let mut m: IndexMap<String, Value> = IndexMap::new();
        m.insert("method".into(), Value::text(method.clone()));
        m.insert("path".into(), Value::text(url_decode(&path)));
        let mut q = IndexMap::new();
        for pair in query.split('&').filter(|s| !s.is_empty()) {
            let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
            let v = url_decode(v);
            q.insert(url_decode(k), v.parse::<f64>().map(Value::Num).unwrap_or(Value::text(v)));
        }
        m.insert("query".into(), Value::map(q));
        let body = if ct.contains("x-www-form-urlencoded") {
            let mut f = IndexMap::new();
            for pair in body_text.split('&').filter(|s| !s.is_empty()) {
                let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
                f.insert(url_decode(k), Value::text(url_decode(v)));
            }
            Value::map(f)
        } else if body_text.is_empty() {
            Value::Nothing
        } else {
            parse_body(body_text, &ct)
        };
        m.insert("body".into(), body);
        let mut headers = IndexMap::new();
        for h in req.headers() {
            headers.insert(h.field.as_str().as_str().to_lowercase(), Value::text(h.value.as_str().to_string()));
        }
        m.insert("headers".into(), Value::map(headers));

        // find a route
        let mut found = None;
        for (i, r) in it.web.routes.iter().enumerate() {
            let method_ok = match &r.method {
                None => true,
                Some(want) => *want == method || (want == "GET" && method == "HEAD"),
            };
            if !method_ok {
                continue;
            }
            if let Some(params) = match_route(&r.pattern, &path) {
                found = Some((i, params));
                break;
            }
        }

        let reply = match found {
            Some((i, params)) => {
                for (k, v) in params {
                    let val = v.parse::<f64>().map(Value::Num).unwrap_or(Value::text(v));
                    m.entry(k).or_insert(val);
                }
                let body = it.web.routes[i].body.clone();
                it.web.reply = None;
                let mut frame = crate::interp::Frame::default();
                frame.insert("request".to_string(), Value::map(m));
                it.frames.push(frame);
                let r = it.exec_block(&body);
                it.frames.pop();
                match r {
                    Ok(()) | Err(Flow::Return(_)) | Err(Flow::Break) | Err(Flow::Continue) => {}
                    Err(Flow::Err(e)) => {
                        eprintln!("Error on line {} while answering {} {}: {}", e.line, method, path, e.msg);
                        it.web.reply = Some(Reply {
                            status: 500,
                            content_type: "application/json".into(),
                            body: format!("{{\"error\":{}}}", to_json(&Value::text(e.msg))).into_bytes(),
                        });
                    }
                    Err(Flow::Quit) => {
                        let _ = req.respond(tiny_http::Response::from_string("stopped"));
                        return 0;
                    }
                    Err(_) => {}
                }
                it.web.reply.take().unwrap_or(Reply { status: 204, content_type: "text/plain".into(), body: Vec::new() })
            }
            None => {
                // static files
                let mut rep = None;
                if method == "GET" || method == "HEAD" {
                    let rel = url_decode(path.trim_start_matches('/'));
                    if !rel.split('/').any(|s| s == "..") {
                        for d in &it.web.static_dirs {
                            let mut p = d.join(&rel);
                            if p.is_dir() {
                                p = p.join("index.html");
                            }
                            if let Ok(b) = std::fs::read(&p) {
                                rep = Some(Reply { status: 200, content_type: mime_for(&p.to_string_lossy()).into(), body: b });
                                break;
                            }
                        }
                    }
                }
                rep.unwrap_or(Reply {
                    status: 404,
                    content_type: "application/json".into(),
                    body: format!("{{\"error\":\"Nothing at {}\"}}", path.replace('"', "")).into_bytes(),
                })
            }
        };
        println!("{} {} -> {}", method, path, reply.status);
        let header = tiny_http::Header::from_bytes(&b"Content-Type"[..], reply.content_type.as_bytes()).unwrap();
        let cors = tiny_http::Header::from_bytes(&b"Access-Control-Allow-Origin"[..], &b"*"[..]).unwrap();
        let resp = tiny_http::Response::from_data(reply.body).with_status_code(reply.status).with_header(header).with_header(cors);
        let _ = req.respond(resp);
        handled += 1;
        if max.map_or(false, |m| handled >= m) {
            break;
        }
    }
    0
}

#[cfg(not(feature = "desktop"))]
pub fn fetch(it: &mut Interp, _url: &str, _method: &str, _body: Option<&Value>, _headers: Option<&Value>) -> R<Value> {
    it.fail("Web requests aren't available here yet. They work in the desktop version of Plain.")
}

#[cfg(not(feature = "desktop"))]
pub fn download(it: &mut Interp, _url: &str, _file: &str) -> R<Value> {
    it.fail("Downloads aren't available here yet. They work in the desktop version of Plain.")
}
