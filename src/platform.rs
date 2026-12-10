// Small layer over the computer Plain runs on, so the same interpreter works
// on desktops, in web browsers and on phones.
use std::path::Path;

/// Pack format used by `plain build`: the main file's name, then every file.
#[allow(dead_code)]
pub fn parse_pack(pack: &[u8]) -> Option<(String, Vec<(String, Vec<u8>)>)> {
    let mut pos = 0usize;
    let rd_u32 = |pos: &mut usize| -> Option<u32> {
        let v = u32::from_le_bytes(pack.get(*pos..*pos + 4)?.try_into().ok()?);
        *pos += 4;
        Some(v)
    };
    let ml = rd_u32(&mut pos)? as usize;
    let main_rel = String::from_utf8_lossy(pack.get(pos..pos + ml)?).to_string();
    pos += ml;
    let count = rd_u32(&mut pos)?;
    let mut files = Vec::new();
    for _ in 0..count {
        let nl = rd_u32(&mut pos)? as usize;
        let rel = String::from_utf8_lossy(pack.get(pos..pos + nl)?).to_string();
        pos += nl;
        let dl = u64::from_le_bytes(pack.get(pos..pos + 8)?.try_into().ok()?) as usize;
        pos += 8;
        let data = pack.get(pos..pos + dl)?.to_vec();
        pos += dl;
        if rel.split('/').any(|s| s == "..") || rel.starts_with('/') {
            continue;
        }
        files.push((rel, data));
    }
    Some((main_rel, files))
}

pub fn make_pack(main_rel: &str, files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut pack = Vec::new();
    pack.extend_from_slice(&(main_rel.len() as u32).to_le_bytes());
    pack.extend_from_slice(main_rel.as_bytes());
    pack.extend_from_slice(&(files.len() as u32).to_le_bytes());
    for (rel, data) in files {
        pack.extend_from_slice(&(rel.len() as u32).to_le_bytes());
        pack.extend_from_slice(rel.as_bytes());
        pack.extend_from_slice(&(data.len() as u64).to_le_bytes());
        pack.extend_from_slice(data);
    }
    pack
}

pub fn load_image(path: &Path) -> Result<image::RgbaImage, String> {
    let bytes = read(path).map_err(|e| e.to_string())?;
    image::load_from_memory(&bytes).map(|i| i.to_rgba8()).map_err(|e| e.to_string())
}

pub fn read_string(path: &Path) -> std::io::Result<String> {
    let b = read(path)?;
    String::from_utf8(b).map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidData, "the file isn't text"))
}

#[cfg(feature = "desktop")]
mod imp {
    use std::path::Path;
    use std::sync::OnceLock;
    static START: OnceLock<std::time::Instant> = OnceLock::new();

    pub fn now() -> f64 {
        START.get_or_init(std::time::Instant::now).elapsed().as_secs_f64()
    }
    pub fn unix_time() -> f64 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
    }
    pub fn read(p: &Path) -> std::io::Result<Vec<u8>> {
        std::fs::read(p)
    }
    pub fn write(p: &Path, data: &[u8], append: bool) -> std::io::Result<()> {
        use std::io::Write;
        if append {
            let needs_break = std::fs::read(p).map(|b| !b.is_empty() && !b.ends_with(b"\n")).unwrap_or(false);
            let mut f = std::fs::OpenOptions::new().create(true).append(true).open(p)?;
            if needs_break {
                f.write_all(b"\n")?;
            }
            f.write_all(data)?;
            if !data.ends_with(b"\n") {
                f.write_all(b"\n")?;
            }
            Ok(())
        } else {
            std::fs::write(p, data)
        }
    }
    pub fn exists(p: &Path) -> bool {
        p.exists()
    }
    pub fn remove(p: &Path) -> std::io::Result<()> {
        std::fs::remove_file(p)
    }
    pub fn print(s: &str) {
        println!("{}", s);
        use std::io::Write;
        let _ = std::io::stdout().flush();
    }
    pub fn ask(q: &str) -> Option<String> {
        use std::io::Write;
        print!("{} ", q);
        let _ = std::io::stdout().flush();
        let mut line = String::new();
        if std::io::stdin().read_line(&mut line).unwrap_or(0) == 0 {
            return None;
        }
        Some(line.trim_end_matches(['\n', '\r']).to_string())
    }
    pub fn sleep(secs: f64) {
        std::thread::sleep(std::time::Duration::from_secs_f64(secs));
    }
}

/// Browsers and phones: files come from the program's pack and live in memory.
#[cfg(not(feature = "desktop"))]
mod imp {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::path::Path;

    thread_local! {
        static FILES: RefCell<HashMap<String, Vec<u8>>> = RefCell::new(HashMap::new());
        static OUTPUT: RefCell<Vec<String>> = RefCell::new(Vec::new());
        static START: RefCell<Option<f64>> = RefCell::new(None);
    }

    fn key(p: &Path) -> String {
        let s = p.to_string_lossy().replace('\\', "/");
        let mut parts: Vec<&str> = Vec::new();
        for seg in s.split('/') {
            match seg {
                "" | "." => {}
                ".." => {
                    parts.pop();
                }
                x => parts.push(x),
            }
        }
        parts.join("/")
    }

    pub fn add_file(name: &str, data: Vec<u8>) {
        FILES.with(|f| f.borrow_mut().insert(key(Path::new(name)), data));
    }
    pub fn output() -> Vec<String> {
        OUTPUT.with(|o| o.borrow().clone())
    }
    pub fn now() -> f64 {
        let t = macroquad::miniquad::date::now();
        START.with(|s| {
            let mut s = s.borrow_mut();
            let start = *s.get_or_insert(t);
            t - start
        })
    }
    pub fn unix_time() -> f64 {
        macroquad::miniquad::date::now()
    }
    pub fn read(p: &Path) -> std::io::Result<Vec<u8>> {
        FILES.with(|f| f.borrow().get(&key(p)).cloned()).ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "file not found"))
    }
    pub fn write(p: &Path, data: &[u8], append: bool) -> std::io::Result<()> {
        FILES.with(|f| {
            let mut f = f.borrow_mut();
            let e = f.entry(key(p)).or_default();
            if append {
                if !e.is_empty() && !e.ends_with(b"\n") {
                    e.push(b'\n');
                }
                e.extend_from_slice(data);
                if !data.ends_with(b"\n") {
                    e.push(b'\n');
                }
            } else {
                *e = data.to_vec();
            }
        });
        Ok(())
    }
    pub fn exists(p: &Path) -> bool {
        FILES.with(|f| f.borrow().contains_key(&key(p)))
    }
    pub fn remove(p: &Path) -> std::io::Result<()> {
        FILES.with(|f| f.borrow_mut().remove(&key(p)));
        Ok(())
    }
    pub fn print(s: &str) {
        OUTPUT.with(|o| o.borrow_mut().push(s.to_string()));
        super::js_print(s);
    }
    pub fn ask(q: &str) -> Option<String> {
        super::js_ask(q)
    }
    pub fn sleep(_secs: f64) {}
}

pub use imp::*;

#[cfg(target_arch = "wasm32")]
extern "C" {
    fn plain_print(ptr: *const u8, len: u32);
    fn plain_ask(ptr: *const u8, len: u32) -> i32;
    fn plain_answer_read(ptr: *mut u8, len: u32);
    fn plain_code_len() -> u32;
    fn plain_code_read(ptr: *mut u8, len: u32);
}

#[cfg(target_arch = "wasm32")]
pub fn js_print(s: &str) {
    unsafe { plain_print(s.as_ptr(), s.len() as u32) }
}

#[cfg(target_arch = "wasm32")]
pub fn js_ask(q: &str) -> Option<String> {
    let n = unsafe { plain_ask(q.as_ptr(), q.len() as u32) };
    if n < 0 {
        return None;
    }
    let mut buf = vec![0u8; n as usize];
    unsafe { plain_answer_read(buf.as_mut_ptr(), n as u32) };
    Some(String::from_utf8_lossy(&buf).to_string())
}

/// Code passed in by the web page (the online playground), if any.
#[cfg(target_arch = "wasm32")]
pub fn js_code() -> Option<String> {
    let n = unsafe { plain_code_len() };
    if n == 0 {
        return None;
    }
    let mut buf = vec![0u8; n as usize];
    unsafe { plain_code_read(buf.as_mut_ptr(), n) };
    Some(String::from_utf8_lossy(&buf).to_string())
}

#[cfg(all(not(feature = "desktop"), not(target_arch = "wasm32")))]
pub fn js_print(s: &str) {
    println!("{}", s);
}

#[cfg(all(not(feature = "desktop"), not(target_arch = "wasm32")))]
pub fn js_ask(_q: &str) -> Option<String> {
    None
}
