// Plain interpreter: runs the syntax tree.
use crate::ast::*;
use crate::game::GameState;
use crate::parser::{suggest, BUILTINS};
use crate::ui::AppState;
use crate::value::*;
use indexmap::IndexMap;
use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::{Rng, SeedableRng};
use rustc_hash::FxHashMap;
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

pub struct PlainError {
    pub line: usize,
    pub msg: String,
}

pub enum Flow {
    Break,
    Continue,
    Return(Value),
    Quit,
    StartGame,
    StartApp,
    StartServer(u16),
    Err(PlainError),
}

pub type R<X> = Result<X, Flow>;

/// Local names of one running command. Commands have few names, so a short
/// list is faster to search than a hash table.
#[derive(Default, Clone)]
pub struct Frame(Vec<(Rc<str>, Value)>);

impl Frame {
    pub fn get(&self, k: &str) -> Option<&Value> {
        self.0.iter().find(|(n, _)| &**n == k).map(|(_, v)| v)
    }
    pub fn get_mut(&mut self, k: &str) -> Option<&mut Value> {
        self.0.iter_mut().find(|(n, _)| &**n == k).map(|(_, v)| v)
    }
    pub fn insert(&mut self, k: String, v: Value) {
        match self.get_mut(&k) {
            Some(slot) => *slot = v,
            None => self.0.push((Rc::from(k.as_str()), v)),
        }
    }
    pub fn push_new(&mut self, k: Rc<str>, v: Value) {
        self.0.push((k, v));
    }
    pub fn clear(&mut self) {
        self.0.clear();
    }
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(|(k, _)| &**k)
    }
    pub fn iter(&self) -> impl Iterator<Item = (String, &Value)> {
        self.0.iter().map(|(k, v)| (k.to_string(), v))
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl FromIterator<(String, Value)> for Frame {
    fn from_iter<I: IntoIterator<Item = (String, Value)>>(it: I) -> Self {
        let mut f = Frame::default();
        for (k, v) in it {
            f.insert(k, v);
        }
        f
    }
}

pub struct Interp {
    pub globals: FxHashMap<String, Value>,
    pub frames: Vec<Frame>,
    pub frame_pool: Vec<Frame>,
    pub line: usize,
    pub start: Instant,
    pub rng: StdRng,
    pub game: GameState,
    pub app: AppState,
    pub base_dir: PathBuf,
    pub next_id: u64,
    pub in_ui_frame: bool,
    pub web: crate::web::WebState,
    pub dbs: HashMap<String, rusqlite::Connection>,
    pub imported: HashSet<PathBuf>,
}

impl Interp {
    pub fn new(base_dir: PathBuf) -> Self {
        Interp {
            globals: FxHashMap::default(),
            frames: Vec::new(),
            frame_pool: Vec::new(),
            line: 0,
            start: Instant::now(),
            rng: StdRng::from_entropy(),
            game: GameState::default(),
            app: AppState::default(),
            base_dir,
            next_id: 1,
            in_ui_frame: false,
            web: Default::default(),
            dbs: HashMap::new(),
            imported: HashSet::new(),
        }
    }

    pub fn fail<X>(&self, msg: impl Into<String>) -> R<X> {
        Err(Flow::Err(PlainError { line: self.line, msg: msg.into() }))
    }

    pub fn path(&self, p: &str) -> PathBuf {
        let pb = PathBuf::from(p);
        if pb.is_absolute() {
            pb
        } else {
            self.base_dir.join(pb)
        }
    }

    // ---------- variables ----------
    pub fn get_var(&self, n: &str) -> Option<Value> {
        if let Some(f) = self.frames.last() {
            if let Some(v) = f.get(n) {
                return Some(v.clone());
            }
        }
        self.globals.get(n).cloned()
    }

    pub fn set_var(&mut self, n: &str, v: Value) {
        if let Some(f) = self.frames.last_mut() {
            if let Some(slot) = f.get_mut(n) {
                *slot = v;
                return;
            }
            if !self.globals.contains_key(n) {
                f.insert(n.to_string(), v);
                return;
            }
        }
        match self.globals.get_mut(n) {
            Some(slot) => *slot = v,
            None => {
                self.globals.insert(n.to_string(), v);
            }
        }
    }

    fn unknown_var<X>(&self, n: &str) -> R<X> {
        let mut names: Vec<&str> = self.globals.keys().map(|s| s.as_str()).collect();
        if let Some(f) = self.frames.last() {
            names.extend(f.keys());
        }
        let hint = suggest(n, &names).map(|s| format!(" Did you mean '{}'?", s)).unwrap_or_default();
        self.fail(format!("I don't know what '{}' is yet. Set it first, like: set {} to 0.{}", n, n, hint))
    }

    // ---------- running ----------
    pub fn run_program(&mut self, prog: &[Stmt]) -> R<()> {
        for s in prog {
            if let S::Func(f) = &s.kind {
                self.globals.insert(f.name.clone(), Value::Func(f.clone()));
            }
        }
        self.exec_block(prog)
    }

    pub fn exec_block(&mut self, b: &[Stmt]) -> R<()> {
        for s in b {
            self.exec(s)?;
        }
        Ok(())
    }

    pub fn exec(&mut self, s: &Stmt) -> R<()> {
        self.line = s.line;
        match &s.kind {
            S::Set(t, e) => {
                let v = self.eval(e)?;
                self.assign(t, v)
            }
            S::Remember(n, e) => {
                if self.get_var(n).is_none() {
                    let v = self.eval(e)?;
                    self.globals.insert(n.clone(), v);
                }
                Ok(())
            }
            S::Say(items) => {
                let mut parts = Vec::new();
                for e in items {
                    parts.push(self.eval(e)?.to_string());
                }
                let out = parts.join(" ");
                println!("{}", out);
                let _ = std::io::stdout().flush();
                Ok(())
            }
            S::If(branches, els) => {
                for (c, b) in branches {
                    if self.eval(c)?.truthy() {
                        return self.exec_block(b);
                    }
                }
                if let Some(b) = els {
                    self.exec_block(b)?;
                }
                Ok(())
            }
            S::Times(n, b) => {
                let n = self.eval_num(n, "repeat ... times")?;
                let mut i = 0.0;
                while i < n.floor() {
                    i += 1.0;
                    match self.exec_block(b) {
                        Err(Flow::Break) => break,
                        Err(Flow::Continue) => continue,
                        r => r?,
                    }
                }
                Ok(())
            }
            S::While(c, b, until) => {
                loop {
                    let v = self.eval(c)?.truthy();
                    if v == *until {
                        break;
                    }
                    match self.exec_block(b) {
                        Err(Flow::Break) => break,
                        Err(Flow::Continue) => continue,
                        r => r?,
                    }
                }
                Ok(())
            }
            S::Forever(b) => loop {
                match self.exec_block(b) {
                    Err(Flow::Break) => return Ok(()),
                    Err(Flow::Continue) => continue,
                    r => r?,
                }
            },
            S::ForEach(v, v2, e, b) => {
                let coll = self.eval(e)?;
                let items: Vec<(Value, Value)> = match &coll {
                    Value::List(l) => l.borrow().iter().enumerate().map(|(i, x)| (x.clone(), Value::Num(i as f64 + 1.0))).collect(),
                    Value::Map(m) => m
                        .borrow()
                        .iter()
                        .filter(|(k, _)| !k.starts_with("__"))
                        .map(|(k, x)| (Value::text(k.clone()), x.clone()))
                        .collect(),
                    Value::Text(t) => t.chars().enumerate().map(|(i, c)| (Value::text(c.to_string()), Value::Num(i as f64 + 1.0))).collect(),
                    Value::Num(n) => (1..=(*n as i64).max(0)).map(|i| (Value::Num(i as f64), Value::Num(i as f64))).collect(),
                    Value::Nothing => vec![],
                    other => return self.fail(format!("I can't go through each item of a {}", other.kind())),
                };
                let is_map = matches!(coll, Value::Map(_));
                for (a, bval) in items {
                    match v2 {
                        Some(v2n) => {
                            if is_map {
                                self.set_var(v, a);
                                self.set_var(v2n, bval);
                            } else {
                                self.set_var(v, a);
                                self.set_var(v2n, bval);
                            }
                        }
                        None => self.set_var(v, a),
                    }
                    match self.exec_block(b) {
                        Err(Flow::Break) => break,
                        Err(Flow::Continue) => continue,
                        r => r?,
                    }
                }
                Ok(())
            }
            S::ForRange(v, a, bb, step, b) => {
                let a = self.eval_num(a, "for each ... from")?;
                let end = self.eval_num(bb, "for each ... to")?;
                let step = match step {
                    Some(s) => self.eval_num(s, "by")?,
                    None => {
                        if end >= a {
                            1.0
                        } else {
                            -1.0
                        }
                    }
                };
                if step == 0.0 {
                    return self.fail("The step can't be 0");
                }
                let mut i = a;
                while (step > 0.0 && i <= end + 1e-9) || (step < 0.0 && i >= end - 1e-9) {
                    self.set_var(v, Value::Num(i));
                    match self.exec_block(b) {
                        Err(Flow::Break) => break,
                        Err(Flow::Continue) => {}
                        r => r?,
                    }
                    i += step;
                }
                Ok(())
            }
            S::Change(op, e, t) => {
                let amount = self.eval(e)?;
                let cur = self.eval_target_or_nothing(t)?;
                match (op, &cur) {
                    (Change::Add, Value::List(l)) => {
                        l.borrow_mut().push(amount);
                        return Ok(());
                    }
                    (Change::Add, Value::Text(s)) => {
                        let ns = format!("{}{}", s, amount);
                        return self.assign(t, Value::text(ns));
                    }
                    _ => {}
                }
                let c = match &cur {
                    Value::Nothing => 0.0,
                    v => match v.num() {
                        Some(n) => n,
                        None => return self.fail(format!("I can't do math on {} because it's {}", self.target_name(t), article(v.kind()))),
                    },
                };
                let a = match amount.num() {
                    Some(n) => n,
                    None => return self.fail(format!("I expected a number here, but got {}", article(amount.kind()))),
                };
                let r = match op {
                    Change::Add => c + a,
                    Change::Sub => c - a,
                    Change::Mul => c * a,
                    Change::Div => {
                        if a == 0.0 {
                            return self.fail("You can't divide by zero");
                        }
                        c / a
                    }
                };
                self.assign(t, Value::Num(r))
            }
            S::Remove(e, t) => {
                let item = self.eval(e)?;
                let coll = self.eval(t)?;
                match coll {
                    Value::List(l) => {
                        let mut l = l.borrow_mut();
                        if let Some(pos) = l.iter().position(|x| x.same(&item)) {
                            l.remove(pos);
                        }
                        Ok(())
                    }
                    Value::Map(m) => {
                        m.borrow_mut().shift_remove(&item.to_string());
                        Ok(())
                    }
                    Value::Text(s) => {
                        let ns = s.replace(&item.to_string(), "");
                        self.assign(t, Value::text(ns))
                    }
                    other => self.fail(format!("I can't remove things from {}", article(other.kind()))),
                }
            }
            S::Insert(e, t, at) => {
                let item = self.eval(e)?;
                let coll = self.eval(t)?;
                let l = match coll {
                    Value::List(l) => l,
                    other => return self.fail(format!("I can only insert into a list, not {}", article(other.kind()))),
                };
                let len = l.borrow().len();
                let pos = match at {
                    Some(a) => {
                        let p = self.eval_num(a, "at")? as i64;
                        (p - 1).clamp(0, len as i64) as usize
                    }
                    None => 0,
                };
                l.borrow_mut().insert(pos, item);
                Ok(())
            }
            S::Sort(t, by, desc) => {
                let coll = self.eval(t)?;
                match coll {
                    Value::List(l) => {
                        let mut v = l.borrow().clone();
                        sort_values(&mut v, by.as_deref());
                        if *desc {
                            v.reverse();
                        }
                        *l.borrow_mut() = v;
                        Ok(())
                    }
                    Value::Text(s) => {
                        let mut c: Vec<char> = s.chars().collect();
                        c.sort();
                        if *desc {
                            c.reverse();
                        }
                        self.assign(t, Value::text(c.into_iter().collect::<String>()))
                    }
                    other => self.fail(format!("I can only sort a list, not {}", article(other.kind()))),
                }
            }
            S::Reverse(t) => match self.eval(t)? {
                Value::List(l) => {
                    l.borrow_mut().reverse();
                    Ok(())
                }
                Value::Text(s) => self.assign(t, Value::text(s.chars().rev().collect::<String>())),
                other => self.fail(format!("I can't reverse {}", article(other.kind()))),
            },
            S::Shuffle(t) => match self.eval(t)? {
                Value::List(l) => {
                    l.borrow_mut().shuffle(&mut self.rng);
                    Ok(())
                }
                other => self.fail(format!("I can only shuffle a list, not {}", article(other.kind()))),
            },
            S::MakeList(n, items) => {
                let mut v = Vec::new();
                for e in items {
                    v.push(self.eval(e)?);
                }
                let l = Value::list(v);
                self.set_var("it", l.clone());
                self.set_var(n, l);
                Ok(())
            }
            S::MakeMap(n, entries) => {
                let mut m = IndexMap::new();
                for (k, e) in entries {
                    m.insert(k.clone(), self.eval(e)?);
                }
                let v = Value::map(m);
                self.set_var("it", v.clone());
                self.set_var(n, v);
                Ok(())
            }
            S::Func(f) => {
                self.set_var(&f.name, Value::Func(f.clone()));
                Ok(())
            }
            S::Return(e) => {
                let v = match e {
                    Some(e) => self.eval(e)?,
                    None => Value::Nothing,
                };
                Err(Flow::Return(v))
            }
            S::Break => Err(Flow::Break),
            S::Continue => Err(Flow::Continue),
            S::Quit => Err(Flow::Quit),
            S::Ask(q, t) => {
                let q = self.eval(q)?;
                print!("{} ", q);
                let _ = std::io::stdout().flush();
                let mut line = String::new();
                let n = std::io::stdin().read_line(&mut line).unwrap_or(0);
                if n == 0 {
                    return self.assign(t, Value::Nothing);
                }
                let line = line.trim_end_matches(['\n', '\r']).to_string();
                let v = match line.trim().parse::<f64>() {
                    Ok(n) if !line.trim().is_empty() => Value::Num(n),
                    _ => Value::text(line),
                };
                self.assign(t, v)
            }
            S::ReadFile(f, t) => {
                let f = self.eval(f)?.to_string();
                match std::fs::read_to_string(self.path(&f)) {
                    Ok(s) => self.assign(t, Value::text(s)),
                    Err(e) => self.fail(format!("I couldn't read the file \"{}\": {}", f, e)),
                }
            }
            S::WriteFile(e, f, append) => {
                let v = self.eval(e)?;
                let f = self.eval(f)?.to_string();
                let text = match &v {
                    Value::List(_) | Value::Map(_) => to_json(&v),
                    other => other.to_string(),
                };
                let p = self.path(&f);
                let res = if *append {
                    let needs_break = std::fs::read(&p).map(|b| !b.is_empty() && !b.ends_with(b"\n")).unwrap_or(false);
                    std::fs::OpenOptions::new().create(true).append(true).open(&p).and_then(|mut file| {
                        if needs_break {
                            file.write_all(b"\n")?;
                        }
                        file.write_all(text.as_bytes())?;
                        if !text.ends_with('\n') {
                            file.write_all(b"\n")?;
                        }
                        Ok(())
                    })
                } else {
                    std::fs::write(&p, text)
                };
                res.or_else(|e| self.fail(format!("I couldn't write the file \"{}\": {}", f, e)))
            }
            S::DeleteFile(f) => {
                let f = self.eval(f)?.to_string();
                std::fs::remove_file(self.path(&f)).or_else(|e| self.fail(format!("I couldn't delete \"{}\": {}", f, e)))
            }
            S::Wait(e, mult) => {
                let n = self.eval_num(e, "wait")? * mult;
                if n > 0.0 {
                    std::thread::sleep(std::time::Duration::from_secs_f64(n));
                }
                Ok(())
            }
            S::Use(m) => match m.as_str() {
                "game" | "games" | "graphics" | "ui" | "app" | "apps" | "window" | "web" | "files" | "math" | "text" | "3d" | "physics"
                | "database" | "db" | "server" | "internet" => Ok(()),
                other => self.import(other),
            },
            S::Try(a, b) => match self.exec_block(a) {
                Err(Flow::Err(e)) => {
                    self.set_var("error", Value::text(e.msg));
                    self.exec_block(b)
                }
                r => r,
            },
            S::Fail(e) => {
                let v = self.eval(e)?;
                self.fail(v.to_string())
            }
            S::Expr(e) => {
                self.eval(e)?;
                Ok(())
            }
            // ----- game & window -----
            S::Window(title, size) => {
                let t = self.eval(title)?.to_string();
                let (w, h) = match size {
                    Some((a, b)) => (self.eval_num(a, "window width")?, self.eval_num(b, "window height")?),
                    None => (800.0, 600.0),
                };
                self.game.window = Some((t.clone(), w as f32, h as f32));
                self.app.title = t;
                self.app.size = (w as f32, h as f32);
                Ok(())
            }
            S::LoadImage(p, n) => {
                let path = self.eval(p)?.to_string();
                let full = self.path(&path);
                let img = match image::open(&full) {
                    Ok(i) => i.to_rgba8(),
                    Err(e) => return self.fail(format!("I couldn't load the image \"{}\": {}", path, e)),
                };
                let mut m = IndexMap::new();
                m.insert("__kind".into(), Value::text("image"));
                m.insert("path".into(), Value::text(full.to_string_lossy().to_string()));
                m.insert("width".into(), Value::Num(img.width() as f64));
                m.insert("height".into(), Value::Num(img.height() as f64));
                self.game.preload_image(&full.to_string_lossy(), img);
                self.set_var(n, Value::map(m));
                Ok(())
            }
            S::LoadSound(p, n) => {
                let path = self.eval(p)?.to_string();
                let full = self.path(&path);
                match std::fs::read(&full) {
                    Ok(bytes) => self.game.preload_sound(&full.to_string_lossy(), bytes),
                    Err(e) => return self.fail(format!("I couldn't load the sound \"{}\": {}", path, e)),
                }
                let mut m = IndexMap::new();
                m.insert("__kind".into(), Value::text("sound"));
                m.insert("path".into(), Value::text(full.to_string_lossy().to_string()));
                self.set_var(n, Value::map(m));
                Ok(())
            }
            S::MakeSprite(spec) => self.make_sprite(spec),
            S::EveryFrame(b) => {
                self.game.frame_handlers.push(Rc::new(b.clone()));
                Ok(())
            }
            S::Every(e, b) => {
                let secs = self.eval_num(e, "every")?;
                if secs <= 0.0 {
                    return self.fail("The time for 'every' must be more than 0");
                }
                self.game.timers.push((secs, secs, Rc::new(b.clone())));
                Ok(())
            }
            S::WhenKey(k, b) => {
                self.game.key_handlers.push((k.clone(), Rc::new(b.clone())));
                Ok(())
            }
            S::WhenMouse(b) => {
                self.game.mouse_handlers.push(Rc::new(b.clone()));
                Ok(())
            }
            S::Move(t, dir, e, per) => {
                let mut amt = self.eval_num(e, "move")?;
                if *per {
                    amt *= self.game.dt as f64;
                }
                let obj = self.sprite_of(t)?;
                if obj.is_kind("object3d") {
                    let yaw = obj.getf("rotation").to_radians();
                    let (dx, dy, dz) = match dir {
                        Dir::Up => (0.0, amt, 0.0),
                        Dir::Down => (0.0, -amt, 0.0),
                        Dir::Forward => (yaw.sin() * amt, 0.0, yaw.cos() * amt),
                        Dir::Right => (-yaw.cos() * amt, 0.0, yaw.sin() * amt),
                        Dir::Left => (yaw.cos() * amt, 0.0, -yaw.sin() * amt),
                    };
                    obj.set("x", Value::Num(obj.getf("x") + dx));
                    obj.set("y", Value::Num(obj.getf("y") + dy));
                    obj.set("z", Value::Num(obj.getf("z") + dz));
                    return Ok(());
                }
                let (dx, dy) = match dir {
                    Dir::Left => (-amt, 0.0),
                    Dir::Right => (amt, 0.0),
                    Dir::Up => (0.0, -amt),
                    Dir::Down => (0.0, amt),
                    Dir::Forward => {
                        let r = obj.getf("rotation").to_radians();
                        (r.sin() * amt, -r.cos() * amt)
                    }
                };
                obj.set("x", Value::Num(obj.getf("x") + dx));
                obj.set("y", Value::Num(obj.getf("y") + dy));
                Ok(())
            }
            S::MoveTo(t, x, y, z) => {
                let x = self.eval_num(x, "x")?;
                let y = self.eval_num(y, "y")?;
                let z = match z {
                    Some(z) => Some(self.eval_num(z, "z")?),
                    None => None,
                };
                let obj = self.sprite_of(t)?;
                obj.set("x", Value::Num(x));
                obj.set("y", Value::Num(y));
                if let Some(z) = z {
                    obj.set("z", Value::Num(z));
                }
                Ok(())
            }
            S::Turn(t, e, per, absolute) => {
                let mut a = self.eval_num(e, "turn")?;
                if *per {
                    a *= self.game.dt as f64;
                }
                let obj = self.sprite_of(t)?;
                if obj.is_kind("object3d") && !*absolute {
                    a = -a;
                }
                let r = if *absolute { a } else { obj.getf("rotation") + a };
                obj.set("rotation", Value::Num(r.rem_euclid(360.0)));
                Ok(())
            }
            S::KeepInside(t) => {
                let obj = self.sprite_of(t)?;
                let (ww, wh) = self.game.size();
                let w = obj.getf("width");
                let h = obj.getf("height");
                obj.set("x", Value::Num(obj.getf("x").clamp(0.0, (ww as f64 - w).max(0.0))));
                obj.set("y", Value::Num(obj.getf("y").clamp(0.0, (wh as f64 - h).max(0.0))));
                Ok(())
            }
            S::Play(e, looping) => {
                let v = self.eval(e)?;
                let p = if v.is_kind("sound") { v.get("path").to_string() } else { self.path(&v.to_string()).to_string_lossy().to_string() };
                if !self.game.sounds.contains_key(&p) {
                    if let Ok(bytes) = std::fs::read(&p) {
                        self.game.preload_sound(&p, bytes);
                    }
                }
                self.game.play_queue.push((p, *looping));
                Ok(())
            }
            S::StopSounds => {
                self.game.stop_all = true;
                Ok(())
            }
            S::Shake => {
                self.game.shake = 0.35;
                Ok(())
            }
            S::ShowMessage(e) => {
                let v = self.eval(e)?.to_string();
                self.game.message = Some(v.clone());
                self.app.message = Some(v);
                Ok(())
            }
            S::HideMessage => {
                self.game.message = None;
                self.app.message = None;
                Ok(())
            }
            S::StopGame => {
                self.game.stopped = true;
                Ok(())
            }
            S::ResumeGame => {
                self.game.stopped = false;
                Ok(())
            }
            S::StartGame => {
                if self.game.running {
                    return Ok(());
                }
                Err(Flow::StartGame)
            }
            S::Draw(d) => self.draw(d),
            S::Background(e) => {
                let v = self.eval(e)?;
                match color_of(&v) {
                    Some(c) => {
                        if self.in_ui_frame {
                            self.ui_background(c);
                        } else {
                            self.game.background = c;
                            self.app.background = Some(c);
                        }
                        Ok(())
                    }
                    None => self.fail(format!("I don't know the color \"{}\"", v)),
                }
            }
            // ----- apps -----
            S::Screen(title, icon, b) => {
                let t = self.eval(title)?.to_string();
                self.app.screens.push((t, icon.clone(), Rc::new(b.clone())));
                Ok(())
            }
            S::Theme(t) => {
                self.app.dark = Some(t == "dark");
                Ok(())
            }
            S::StartApp => {
                if self.app.running {
                    return Ok(());
                }
                Err(Flow::StartApp)
            }
            S::GoTo(e) => {
                let v = self.eval(e)?;
                let name = v.to_string();
                match self.app.screens.iter().position(|(t, _, _)| t.eq_ignore_ascii_case(&name)) {
                    Some(i) => {
                        self.app.current = i;
                        Ok(())
                    }
                    None => self.fail(format!("There's no screen called \"{}\"", name)),
                }
            }
            S::Route(method, path, b) => {
                let p = self.eval(path)?.to_string();
                self.web.routes.push(crate::web::Route { method: method.clone(), pattern: p, body: Rc::new(b.clone()) });
                Ok(())
            }
            S::Reply(e, kind, status, is_error, is_file) => {
                let v = self.eval(e)?;
                let st = match status {
                    Some(x) => Some(self.eval_num(x, "status")? as u16),
                    None => None,
                };
                self.make_reply(v, kind.as_deref(), st, *is_error, *is_file)
            }
            S::ServeFiles(e) => {
                let d = self.eval(e)?.to_string();
                let p = self.path(&d);
                self.web.static_dirs.push(p);
                Ok(())
            }
            S::StartServer(port) => {
                let p = match port {
                    Some(e) => self.eval_num(e, "port")?,
                    None => 8080.0,
                };
                if !(1.0..=65535.0).contains(&p) {
                    return self.fail("A port must be a number from 1 to 65535, like 8080");
                }
                Err(Flow::StartServer(p as u16))
            }
            S::OpenDb(path, n) => {
                let p = self.eval(path)?.to_string();
                let db = self.db_open(&p)?;
                self.set_var(n, db);
                Ok(())
            }
            S::DbSave(e, db, t) => {
                let item = self.eval(e)?;
                let dbv = self.eval(db)?;
                let tn = self.eval(t)?.to_string();
                self.db_save(&item, &dbv, &tn)
            }
            S::DbDelete(e, db, t) => {
                let item = self.eval(e)?;
                let dbv = self.eval(db)?;
                let tn = self.eval(t)?.to_string();
                self.db_delete(&item, &dbv, &tn)
            }
            S::DbClear(db, t) => {
                let dbv = self.eval(db)?;
                let tn = self.eval(t)?.to_string();
                self.db_clear(&dbv, &tn)
            }
            S::Flag(t, flag) => {
                let obj = self.sprite_of(t)?;
                let is3d = obj.is_kind("object3d");
                let ensure_v = |o: &Value| {
                    for k in ["vx", "vy", "vz"] {
                        if o.get(k).num().is_none() {
                            o.set(k, Value::Num(0.0));
                        }
                    }
                };
                match flag.as_str() {
                    "fall" => {
                        obj.set("falls", Value::Bool(true));
                        ensure_v(&obj);
                    }
                    "solid" => obj.set("solid", Value::Bool(true)),
                    "bouncy" | "bounce" => {
                        obj.set("bounce", Value::Num(0.7));
                        ensure_v(&obj);
                    }
                    "float" | "fly" => obj.set("falls", Value::Bool(false)),
                    _ => {
                        obj.set("vx", Value::Num(0.0));
                        obj.set("vy", Value::Num(0.0));
                        if is3d {
                            obj.set("vz", Value::Num(0.0));
                        }
                    }
                }
                Ok(())
            }
            S::Make3D(spec) => self.make_3d(spec),
            S::LoadModel(p, n) => {
                let path = self.eval(p)?.to_string();
                let full = self.path(&path);
                let v = crate::scene3d::load_obj(self, &full)?;
                self.set_var(n, v);
                Ok(())
            }
            S::Camera(at, look) => {
                if let Some([x, y, z]) = at {
                    let p = [self.eval_num(x, "x")? as f32, self.eval_num(y, "y")? as f32, self.eval_num(z, "z")? as f32];
                    self.game.cam_pos = p;
                    self.game.cam_follow = None;
                }
                if let Some([x, y, z]) = look {
                    self.game.cam_target = [self.eval_num(x, "x")? as f32, self.eval_num(y, "y")? as f32, self.eval_num(z, "z")? as f32];
                }
                Ok(())
            }
            S::CameraFollow(who, off) => {
                let v = self.eval(who)?;
                let o = match off {
                    Some([x, y, z]) => [self.eval_num(x, "x")? as f32, self.eval_num(y, "y")? as f32, self.eval_num(z, "z")? as f32],
                    None => [0.0, 4.0, -9.0],
                };
                self.game.cam_follow = Some((v, o));
                Ok(())
            }
            S::Widget(w) => {
                if self.in_ui_frame {
                    self.widget(w)
                } else {
                    self.app.loose.push(s.clone());
                    Ok(())
                }
            }
        }
    }

    fn target_name(&self, t: &Expr) -> String {
        match t {
            Expr::Var(n) => format!("'{}'", n),
            Expr::Prop(o, k) => format!("{}'s {}", self.target_name(o).trim_matches('\''), k),
            _ => "this".into(),
        }
    }

    fn eval_target_or_nothing(&mut self, t: &Expr) -> R<Value> {
        match t {
            Expr::Var(n) => match self.get_var(n) {
                Some(v) => Ok(v),
                None => self.unknown_var(n),
            },
            _ => self.eval(t),
        }
    }

    pub fn sprite_of(&mut self, t: &Expr) -> R<Value> {
        let v = self.eval(t)?;
        match &v {
            Value::Map(_) => Ok(v),
            other => self.fail(format!("I can only move sprites or things with x and y, not {}", article(other.kind()))),
        }
    }

    fn make_sprite(&mut self, spec: &SpriteSpec) -> R<()> {
        let mut m = IndexMap::new();
        m.insert("__kind".to_string(), Value::text("sprite"));
        m.insert("__id".to_string(), Value::Num(self.next_id as f64));
        self.next_id += 1;
        let (mut w, mut h) = (40.0, 40.0);
        if let Some(img) = &spec.image {
            let iv = self.eval(img)?;
            let iv = if iv.is_kind("image") {
                iv
            } else {
                // a path given directly
                let path = iv.to_string();
                let full = self.path(&path);
                let img = match image::open(&full) {
                    Ok(i) => i.to_rgba8(),
                    Err(e) => return self.fail(format!("I couldn't load the image \"{}\": {}", path, e)),
                };
                let mut im = IndexMap::new();
                im.insert("__kind".into(), Value::text("image"));
                im.insert("path".into(), Value::text(full.to_string_lossy().to_string()));
                im.insert("width".into(), Value::Num(img.width() as f64));
                im.insert("height".into(), Value::Num(img.height() as f64));
                self.game.preload_image(&full.to_string_lossy(), img);
                Value::map(im)
            };
            w = iv.getf("width");
            h = iv.getf("height");
            m.insert("image".into(), iv);
        }
        if let Some((a, b)) = &spec.size {
            w = self.eval_num(a, "width")?;
            h = self.eval_num(b, "height")?;
        }
        let (x, y) = match &spec.at {
            Some((a, b)) => (self.eval_num(a, "x")?, self.eval_num(b, "y")?),
            None => (0.0, 0.0),
        };
        m.insert("x".into(), Value::Num(x));
        m.insert("y".into(), Value::Num(y));
        m.insert("width".into(), Value::Num(w));
        m.insert("height".into(), Value::Num(h));
        m.insert("rotation".into(), Value::Num(0.0));
        m.insert("visible".into(), Value::Bool(true));
        m.insert("shape".into(), Value::text(spec.shape.clone().unwrap_or_else(|| "box".into())));
        let color = match &spec.color {
            Some(c) => self.eval(c)?,
            None => Value::text(if spec.image.is_some() { "white" } else { "blue" }),
        };
        m.insert("color".into(), color);
        m.insert("layer".into(), Value::Num(0.0));
        let v = Value::map(m);
        self.set_var("it", v.clone());
        if let Some(n) = &spec.name {
            self.set_var(n, v);
        }
        Ok(())
    }

    // ---------- assignment ----------
    pub fn assign(&mut self, t: &Expr, v: Value) -> R<()> {
        match t {
            Expr::Var(n) => {
                self.set_var(n, v);
                Ok(())
            }
            Expr::Prop(o, k) => {
                let obj = self.eval(o)?;
                match obj {
                    Value::Map(m) => {
                        m.borrow_mut().insert(k.clone(), v);
                        Ok(())
                    }
                    Value::List(l) if k == "first" || k == "last" => {
                        let mut l = l.borrow_mut();
                        if l.is_empty() {
                            return self.fail("The list is empty");
                        }
                        let i = if k == "first" { 0 } else { l.len() - 1 };
                        l[i] = v;
                        Ok(())
                    }
                    other => self.fail(format!("I can't set '{}' on {}. Only maps, things and sprites have properties.", k, article(other.kind()))),
                }
            }
            Expr::Index(o, i) => {
                let obj = self.eval(o)?;
                let idx = self.eval(i)?;
                match obj {
                    Value::List(l) => {
                        let n = match idx.num() {
                            Some(n) => n as i64,
                            None => return self.fail("A list position must be a number"),
                        };
                        let mut l = l.borrow_mut();
                        let len = l.len() as i64;
                        let p = if n < 0 { len + n } else { n - 1 };
                        if p < 0 || p >= len {
                            return self.fail(format!("The list has {} items, so there's no item {}", len, n));
                        }
                        l[p as usize] = v;
                        Ok(())
                    }
                    Value::Map(m) => {
                        m.borrow_mut().insert(idx.to_string(), v);
                        Ok(())
                    }
                    other => self.fail(format!("I can't set an item inside {}", article(other.kind()))),
                }
            }
            _ => self.fail("I can only set a name, a property or an item"),
        }
    }

    pub fn eval_num(&mut self, e: &Expr, what: &str) -> R<f64> {
        let v = self.eval(e)?;
        match v.num() {
            Some(n) => Ok(n),
            None => self.fail(format!("I expected a number for '{}', but got {} ({})", what, article(v.kind()), repr(&v, 1))),
        }
    }

    // ---------- expressions ----------
    pub fn eval(&mut self, e: &Expr) -> R<Value> {
        match e {
            Expr::Num(n) => Ok(Value::Num(*n)),
            Expr::Str(s) => Ok(Value::text(s.clone())),
            Expr::Interp(parts) => {
                let mut s = String::new();
                for p in parts {
                    s.push_str(&self.eval(p)?.to_string());
                }
                Ok(Value::text(s))
            }
            Expr::Bool(b) => Ok(Value::Bool(*b)),
            Expr::Nothing => Ok(Value::Nothing),
            Expr::List(items) => {
                let mut v = Vec::new();
                for i in items {
                    v.push(self.eval(i)?);
                }
                Ok(Value::list(v))
            }
            Expr::Map(items) => {
                let mut m = IndexMap::new();
                for (k, i) in items {
                    m.insert(k.clone(), self.eval(i)?);
                }
                Ok(Value::map(m))
            }
            Expr::Var(n) => match self.get_var(n) {
                Some(Value::Func(f)) if f.params.is_empty() && f.name == *n => self.call_func(&f, vec![]),
                Some(v) => Ok(v),
                None => {
                    if BUILTINS.contains(&n.as_str()) && matches!(n.as_str(), "random" | "now" | "date" | "time" | "frame_time" | "mouse_x" | "mouse_y" | "window_width" | "window_height" | "fps") {
                        return self.call(n, vec![]);
                    }
                    if n == "it" {
                        return Ok(Value::Nothing);
                    }
                    self.unknown_var(n)
                }
            },
            Expr::Prop(o, k) => {
                let obj = self.eval(o)?;
                self.prop(&obj, k)
            }
            Expr::Index(o, i) => {
                let obj = self.eval(o)?;
                let idx = self.eval(i)?;
                self.index(&obj, &idx)
            }
            Expr::Call(n, args) => {
                if n.starts_with("__") && n == "__empty_like" {
                    let v = self.eval(&args[0])?;
                    return Ok(match v {
                        Value::List(_) => Value::list(vec![]),
                        Value::Map(_) => Value::map(IndexMap::new()),
                        Value::Text(_) => Value::text(""),
                        Value::Num(_) => Value::Num(0.0),
                        _ => Value::Nothing,
                    });
                }
                let mut vals = Vec::new();
                for a in args {
                    vals.push(self.eval(a)?);
                }
                self.call(n, vals)
            }
            Expr::Binary(op, a, b) => {
                if *op == Op::And {
                    let l = self.eval(a)?;
                    if !l.truthy() {
                        return Ok(Value::Bool(false));
                    }
                    return Ok(Value::Bool(self.eval(b)?.truthy()));
                }
                if *op == Op::Or {
                    let l = self.eval(a)?;
                    if l.truthy() {
                        return Ok(Value::Bool(true));
                    }
                    return Ok(Value::Bool(self.eval(b)?.truthy()));
                }
                let l = self.eval(a)?;
                let r = self.eval(b)?;
                self.binary(*op, l, r)
            }
            Expr::Not(x) => Ok(Value::Bool(!self.eval(x)?.truthy())),
            Expr::Neg(x) => {
                let v = self.eval(x)?;
                match v.num() {
                    Some(n) => Ok(Value::Num(-n)),
                    None => self.fail(format!("I can't make {} negative", article(v.kind()))),
                }
            }
            Expr::Is(x, check) => {
                let v = self.eval(x)?;
                let r = match check {
                    Check::Empty => match &v {
                        Value::Nothing => true,
                        Value::Text(s) => s.is_empty(),
                        Value::List(l) => l.borrow().is_empty(),
                        Value::Map(m) => m.borrow().is_empty(),
                        _ => false,
                    },
                    Check::Even | Check::Odd => {
                        let n = match v.num() {
                            Some(n) => n,
                            None => return self.fail("Only numbers can be even or odd"),
                        };
                        let even = (n.rem_euclid(2.0)).abs() < 1e-9;
                        if *check == Check::Even {
                            even
                        } else {
                            !even && n.fract() == 0.0
                        }
                    }
                    Check::Nothing => matches!(v, Value::Nothing),
                    Check::Type(t) => match t.as_str() {
                        "number" => matches!(v, Value::Num(_)),
                        "text" => matches!(v, Value::Text(_)),
                        "list" => matches!(v, Value::List(_)),
                        "map" | "thing" => matches!(v, Value::Map(_)),
                        "sprite" => v.is_kind("sprite"),
                        "function" => matches!(v, Value::Func(_)),
                        _ => matches!(v, Value::Bool(_)),
                    },
                    Check::Below => v.getf("y") > self.game.size().1 as f64,
                    Check::Above => v.getf("y") + v.getf("height") < 0.0,
                    Check::OffScreen => {
                        let (ww, wh) = self.game.size();
                        let (x, y, w, h) = (v.getf("x"), v.getf("y"), v.getf("width"), v.getf("height"));
                        x + w < 0.0 || y + h < 0.0 || x > ww as f64 || y > wh as f64
                    }
                };
                Ok(Value::Bool(r))
            }
            Expr::Between(x, a, b) => {
                let x = self.eval_num(x, "between")?;
                let a = self.eval_num(a, "between")?;
                let b = self.eval_num(b, "between")?;
                Ok(Value::Bool(x >= a.min(b) && x <= a.max(b)))
            }
            Expr::Key(k, m) => Ok(Value::Bool(self.game.key(k, *m))),
            Expr::Mouse(m) => Ok(Value::Bool(self.game.mouse(*m))),
            Expr::RandomNum(a, b) => {
                let a = self.eval_num(a, "random")?;
                let b = self.eval_num(b, "random")?;
                let (lo, hi) = (a.min(b), a.max(b));
                if lo.fract() == 0.0 && hi.fract() == 0.0 {
                    Ok(Value::Num(self.rng.gen_range(lo as i64..=hi as i64) as f64))
                } else {
                    Ok(Value::Num(self.rng.gen_range(lo..=hi)))
                }
            }
            Expr::RandomItem(x) => {
                let v = self.eval(x)?;
                match v {
                    Value::List(l) => {
                        let l = l.borrow();
                        if l.is_empty() {
                            return Ok(Value::Nothing);
                        }
                        let i = self.rng.gen_range(0..l.len());
                        Ok(l[i].clone())
                    }
                    Value::Text(s) => {
                        let c: Vec<char> = s.chars().collect();
                        if c.is_empty() {
                            return Ok(Value::text(""));
                        }
                        let i = self.rng.gen_range(0..c.len());
                        Ok(Value::text(c[i].to_string()))
                    }
                    other => self.fail(format!("I can't pick a random item from {}", article(other.kind()))),
                }
            }
            Expr::Lambda(f) => match self.frames.last() {
                Some(fr) if !fr.is_empty() => Ok(Value::Closure(f.clone(), Rc::new(fr.iter().map(|(k, v)| (k, v.clone())).collect()))),
                _ => Ok(Value::Func(f.clone())),
            },
            Expr::DbAll(db, t) => {
                let dbv = self.eval(db)?;
                let tn = self.eval(t)?.to_string();
                self.db_all(&dbv, &tn)
            }
        }
    }

    fn prop(&mut self, obj: &Value, k: &str) -> R<Value> {
        if let Value::Map(m) = obj {
            if let Some(v) = m.borrow().get(k) {
                return Ok(v.clone());
            }
            if let Some(v) = sprite_derived(obj, k) {
                return Ok(v);
            }
            if matches!(k, "length" | "count" | "size" | "keys" | "values") {
                return self.call(k, vec![obj.clone()]);
            }
            return Ok(Value::Nothing);
        }
        match k {
            "length" | "count" | "size" | "first" | "last" | "uppercase" | "lowercase" | "words" | "lines" | "characters"
            | "sum" | "average" | "max" | "min" | "reversed" | "sorted" | "trim" | "number" | "text" | "round" | "abs"
            | "sqrt" | "floor" | "ceiling" | "unique" | "squared" | "type" | "keys" | "values" => self.call(k, vec![obj.clone()]),
            _ => self.fail(format!("{} doesn't have a '{}'", capitalize(&article(obj.kind())), k)),
        }
    }

    fn index(&mut self, obj: &Value, idx: &Value) -> R<Value> {
        match obj {
            Value::List(l) => {
                let n = match idx.num() {
                    Some(n) => n as i64,
                    None => return self.fail("A list position must be a number"),
                };
                let l = l.borrow();
                let len = l.len() as i64;
                let p = if n < 0 { len + n } else { n - 1 };
                if p < 0 || p >= len {
                    return self.fail(format!("The list has {} items, so there's no item {}. Positions start at 1.", len, n));
                }
                Ok(l[p as usize].clone())
            }
            Value::Text(s) => {
                let n = idx.num().unwrap_or(0.0) as i64;
                let c: Vec<char> = s.chars().collect();
                let len = c.len() as i64;
                let p = if n < 0 { len + n } else { n - 1 };
                if p < 0 || p >= len {
                    return self.fail(format!("The text has {} characters, so there's no character {}", len, n));
                }
                Ok(Value::text(c[p as usize].to_string()))
            }
            Value::Map(m) => Ok(m.borrow().get(&idx.to_string()).cloned().unwrap_or(Value::Nothing)),
            other => self.fail(format!("I can't get an item from {}", article(other.kind()))),
        }
    }

    pub fn binary(&mut self, op: Op, l: Value, r: Value) -> R<Value> {
        use Value::*;
        // fast path for plain numbers
        if let (Num(a), Num(b)) = (&l, &r) {
            let (a, b) = (*a, *b);
            match op {
                Op::Add => return Ok(Num(a + b)),
                Op::Sub => return Ok(Num(a - b)),
                Op::Mul => return Ok(Num(a * b)),
                Op::Lt => return Ok(Bool(a < b)),
                Op::Gt => return Ok(Bool(a > b)),
                Op::Le => return Ok(Bool(a <= b)),
                Op::Ge => return Ok(Bool(a >= b)),
                _ => {}
            }
        }
        Ok(match op {
            Op::Add => match (&l, &r) {
                (Num(a), Num(b)) => Num(a + b),
                (Text(a), b) => Value::text(format!("{}{}", a, b)),
                (a, Text(b)) => Value::text(format!("{}{}", a, b)),
                (List(a), List(b)) => {
                    let mut v = a.borrow().clone();
                    v.extend(b.borrow().iter().cloned());
                    Value::list(v)
                }
                (List(a), b) => {
                    let mut v = a.borrow().clone();
                    v.push(b.clone());
                    Value::list(v)
                }
                _ => return self.math_err("add", &l, &r),
            },
            Op::Sub | Op::Mul | Op::Div | Op::Mod | Op::Pow => {
                if let (Op::Mul, Text(s), Num(n)) = (op, &l, &r) {
                    return Ok(Value::text(s.repeat((*n).max(0.0) as usize)));
                }
                let (a, b) = match (l.num(), r.num()) {
                    (Some(a), Some(b)) if !matches!(l, Text(_)) && !matches!(r, Text(_)) => (a, b),
                    _ => {
                        let verb = match op {
                            Op::Sub => "subtract",
                            Op::Mul => "multiply",
                            Op::Div => "divide",
                            Op::Mod => "take the remainder of",
                            _ => "raise",
                        };
                        return self.math_err(verb, &l, &r);
                    }
                };
                match op {
                    Op::Sub => Num(a - b),
                    Op::Mul => Num(a * b),
                    Op::Div => {
                        if b == 0.0 {
                            return self.fail("You can't divide by zero");
                        }
                        Num(a / b)
                    }
                    Op::Mod => {
                        if b == 0.0 {
                            return self.fail("You can't divide by zero");
                        }
                        Num(a.rem_euclid(b))
                    }
                    _ => Num(a.powf(b)),
                }
            }
            Op::Eq => Bool(l.equals(&r)),
            Op::Ne => Bool(!l.equals(&r)),
            Op::Lt | Op::Gt | Op::Le | Op::Ge => {
                let ord = match (&l, &r) {
                    (Text(a), Text(b)) => a.cmp(b),
                    _ => match (l.num(), r.num()) {
                        (Some(a), Some(b)) => a.partial_cmp(&b).unwrap_or(std::cmp::Ordering::Equal),
                        _ => return self.fail(format!("I can't compare {} with {}", article(l.kind()), article(r.kind()))),
                    },
                };
                use std::cmp::Ordering::*;
                Bool(match op {
                    Op::Lt => ord == Less,
                    Op::Gt => ord == Greater,
                    Op::Le => ord != Greater,
                    _ => ord != Less,
                })
            }
            Op::In => return self.binary(Op::Contains, r, l),
            Op::Contains => Bool(match &l {
                List(v) => v.borrow().iter().any(|x| x.equals(&r)),
                Text(s) => s.to_lowercase().contains(&r.to_string().to_lowercase()),
                Map(m) => m.borrow().contains_key(&r.to_string()),
                _ => false,
            }),
            Op::StartsWith => Bool(l.to_string().starts_with(&r.to_string())),
            Op::EndsWith => Bool(l.to_string().ends_with(&r.to_string())),
            Op::Touches => Bool(touches(&l, &r)),
            Op::And | Op::Or => unreachable!(),
        })
    }

    fn math_err<X>(&self, verb: &str, l: &Value, r: &Value) -> R<X> {
        self.fail(format!("I can't {} {} and {}", verb, describe_val(l), describe_val(r)))
    }

    // ---------- calls ----------
    pub fn call_func(&mut self, f: &Rc<FuncDef>, args: Vec<Value>) -> R<Value> {
        if args.len() > f.params.len() {
            return self.fail(format!("'{}' takes {} input(s), but got {}", f.name, f.params.len(), args.len()));
        }
        if self.frames.len() > 2000 {
            return self.fail(format!("'{}' called itself too many times", f.name));
        }
        let mut frame = self.frame_pool.pop().unwrap_or_default();
        let n_args = args.len();
        let mut args = args.into_iter();
        for (i, p) in f.params.iter().enumerate() {
            let v = if i < n_args { args.next().unwrap_or(Value::Nothing) } else { Value::Nothing };
            frame.push_new(p.clone(), v);
        }
        self.frames.push(frame);
        let saved = self.line;
        let r = self.exec_block(&f.body);
        if let Some(mut fr) = self.frames.pop() {
            fr.clear();
            if self.frame_pool.len() < 64 {
                self.frame_pool.push(fr);
            }
        }
        let out = match r {
            Ok(()) => Ok(Value::Nothing),
            Err(Flow::Return(v)) => Ok(v),
            Err(Flow::Break) | Err(Flow::Continue) => Ok(Value::Nothing),
            Err(e) => Err(e),
        };
        if out.is_ok() {
            self.line = saved;
        }
        out
    }

    pub fn call(&mut self, name: &str, args: Vec<Value>) -> R<Value> {
        match self.get_var(name) {
            Some(Value::Func(f)) => return self.call_func(&f, args),
            Some(c @ Value::Closure(..)) => return self.call_value(&c, args),
            _ => {}
        }
        crate::builtins::call_builtin(self, name, args)
    }

    pub fn call_value(&mut self, f: &Value, args: Vec<Value>) -> R<Value> {
        match f {
            Value::Func(f) => self.call_func(f, args),
            Value::Closure(f, env) => {
                let mut frame: Frame = env.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
                for (i, p) in f.params.iter().enumerate() {
                    frame.insert(p.to_string(), args.get(i).cloned().unwrap_or(Value::Nothing));
                }
                self.frames.push(frame);
                let r = self.exec_block(&f.body);
                self.frames.pop();
                match r {
                    Ok(()) => Ok(Value::Nothing),
                    Err(Flow::Return(v)) => Ok(v),
                    Err(Flow::Break) | Err(Flow::Continue) => Ok(Value::Nothing),
                    Err(e) => Err(e),
                }
            }
            Value::Text(name) => {
                let n = name.to_string();
                self.call(&n, args)
            }
            other => self.fail(format!("I can't call {} like a function", article(other.kind()))),
        }
    }

    pub fn collect_sprites(&self) -> Vec<Value> {
        let mut seen: HashSet<usize> = HashSet::new();
        let mut out = Vec::new();
        fn walk(v: &Value, seen: &mut HashSet<usize>, out: &mut Vec<Value>, depth: usize) {
            if depth > 6 {
                return;
            }
            match v {
                Value::Map(m) => {
                    let p = Rc::as_ptr(m) as usize;
                    if !seen.insert(p) {
                        return;
                    }
                    if v.is_kind("sprite") || v.is_kind("object3d") {
                        out.push(v.clone());
                        return;
                    }
                    for x in m.borrow().values() {
                        walk(x, seen, out, depth + 1);
                    }
                }
                Value::List(l) => {
                    let p = Rc::as_ptr(l) as usize;
                    if !seen.insert(p) {
                        return;
                    }
                    for x in l.borrow().iter() {
                        walk(x, seen, out, depth + 1);
                    }
                }
                _ => {}
            }
        }
        let mut keys: Vec<&String> = self.globals.keys().collect();
        keys.sort();
        for k in keys {
            if k == "it" {
                continue;
            }
            walk(&self.globals[k], &mut seen, &mut out, 0);
        }
        out.sort_by(|a, b| {
            let la = a.getf("layer");
            let lb = b.getf("layer");
            la.partial_cmp(&lb).unwrap_or(std::cmp::Ordering::Equal).then(a.getf("__id").partial_cmp(&b.getf("__id")).unwrap_or(std::cmp::Ordering::Equal))
        });
        out
    }

    fn draw(&mut self, d: &Draw) -> R<()> {
        use crate::game::DrawCmd;
        let col = |me: &mut Interp, c: &Option<Expr>, def: [f32; 4]| -> R<[f32; 4]> {
            match c {
                Some(e) => {
                    let v = me.eval(e)?;
                    color_of(&v).map_or_else(|| me.fail(format!("I don't know the color \"{}\"", v)), Ok)
                }
                None => Ok(def),
            }
        };
        let cmd = match d {
            Draw::Text(t, x, y, size, c) => {
                let t = self.eval(t)?.to_string();
                let x = self.eval_num(x, "x")? as f32;
                let y = self.eval_num(y, "y")? as f32;
                let s = match size {
                    Some(s) => self.eval_num(s, "size")? as f32,
                    None => 24.0,
                };
                DrawCmd::Text(t, x, y, s, col(self, c, [1.0; 4])?)
            }
            Draw::Rect(x, y, w, h, c, outline) => DrawCmd::Rect(
                self.eval_num(x, "x")? as f32,
                self.eval_num(y, "y")? as f32,
                self.eval_num(w, "width")? as f32,
                self.eval_num(h, "height")? as f32,
                col(self, c, [1.0; 4])?,
                *outline,
            ),
            Draw::Circle(x, y, r, c, outline) => DrawCmd::Circle(
                self.eval_num(x, "x")? as f32,
                self.eval_num(y, "y")? as f32,
                self.eval_num(r, "radius")? as f32,
                col(self, c, [1.0; 4])?,
                *outline,
            ),
            Draw::Line(x1, y1, x2, y2, c, th) => {
                let t = match th {
                    Some(t) => self.eval_num(t, "thickness")? as f32,
                    None => 2.0,
                };
                DrawCmd::Line(
                    self.eval_num(x1, "x")? as f32,
                    self.eval_num(y1, "y")? as f32,
                    self.eval_num(x2, "x")? as f32,
                    self.eval_num(y2, "y")? as f32,
                    t,
                    col(self, c, [1.0; 4])?,
                )
            }
            Draw::Image(img, x, y, size) => {
                let iv = self.eval(img)?;
                if !iv.is_kind("image") {
                    return self.fail("I can only draw an image you loaded with: load image \"file.png\" as name");
                }
                let (w, h) = match size {
                    Some((a, b)) => (self.eval_num(a, "width")? as f32, self.eval_num(b, "height")? as f32),
                    None => (iv.getf("width") as f32, iv.getf("height") as f32),
                };
                DrawCmd::Image(iv.get("path").to_string(), self.eval_num(x, "x")? as f32, self.eval_num(y, "y")? as f32, w, h)
            }
        };
        self.game.draws.push(cmd);
        Ok(())
    }
}

fn sprite_derived(obj: &Value, k: &str) -> Option<Value> {
    if !obj.is_kind("sprite") {
        return None;
    }
    let (x, y, w, h) = (obj.getf("x"), obj.getf("y"), obj.getf("width"), obj.getf("height"));
    Some(Value::Num(match k {
        "left" => x,
        "right" => x + w,
        "top" => y,
        "bottom" => y + h,
        "center_x" | "middle_x" => x + w / 2.0,
        "center_y" | "middle_y" => y + h / 2.0,
        _ => return None,
    }))
}

pub fn touches(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::List(l), other) | (other, Value::List(l)) => l.borrow().iter().any(|x| touches(x, other)),
        (Value::Map(_), Value::Map(_)) => {
            if !a.get("visible").truthy() && a.is_kind("sprite") || !b.get("visible").truthy() && b.is_kind("sprite") {
                return false;
            }
            if a.is_kind("object3d") && b.is_kind("object3d") {
                let ov = |k: &str, s: &str| (a.getf(k) - b.getf(k)).abs() * 2.0 < a.getf(s) + b.getf(s);
                return ov("x", "width") && ov("y", "height") && ov("z", "depth");
            }
            let (ax, ay, aw, ah) = (a.getf("x"), a.getf("y"), a.getf("width"), a.getf("height"));
            let (bx, by, bw, bh) = (b.getf("x"), b.getf("y"), b.getf("width"), b.getf("height"));
            let circ = |v: &Value| v.get("shape").to_string() == "circle";
            if circ(a) && circ(b) {
                let dx = (ax + aw / 2.0) - (bx + bw / 2.0);
                let dy = (ay + ah / 2.0) - (by + bh / 2.0);
                let r = aw.min(ah) / 2.0 + bw.min(bh) / 2.0;
                return dx * dx + dy * dy < r * r;
            }
            // shrink boxes a little so touches feel fair
            let sa = 0.08;
            let (ax, ay, aw, ah) = (ax + aw * sa, ay + ah * sa, aw * (1.0 - 2.0 * sa), ah * (1.0 - 2.0 * sa));
            let (bx, by, bw, bh) = (bx + bw * sa, by + bh * sa, bw * (1.0 - 2.0 * sa), bh * (1.0 - 2.0 * sa));
            ax < bx + bw && ax + aw > bx && ay < by + bh && ay + ah > by
        }
        _ => false,
    }
}

pub fn sort_values(v: &mut [Value], by: Option<&str>) {
    v.sort_by(|a, b| {
        let (a, b) = match by {
            Some(k) => (a.get(k), b.get(k)),
            None => (a.clone(), b.clone()),
        };
        match (&a, &b) {
            (Value::Num(x), Value::Num(y)) => x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal),
            (Value::Num(_), _) => std::cmp::Ordering::Less,
            (_, Value::Num(_)) => std::cmp::Ordering::Greater,
            _ => a.to_string().to_lowercase().cmp(&b.to_string().to_lowercase()),
        }
    });
}

pub fn article(kind: &str) -> String {
    match kind {
        "nothing" => "nothing".into(),
        "yes/no" => "a yes/no value".into(),
        k if k.starts_with(['a', 'e', 'i', 'o', 'u']) => format!("an {}", k),
        k => format!("a {}", k),
    }
}

fn describe_val(v: &Value) -> String {
    match v {
        Value::Text(s) => format!("the text \"{}\"", s),
        Value::Num(n) => format!("the number {}", fmt_num(*n)),
        other => article(other.kind()),
    }
}

pub fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}
