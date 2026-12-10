// Plain build: turn a program and its files into one program people can run
// without installing Plain. The files are packed onto the end of a copy of
// the Plain runtime; when it starts it finds them and runs the program.
use std::io::Read;
use std::path::{Path, PathBuf};

const MAGIC: &[u8; 8] = b"PLAINPK1";
const MAX_TOTAL: u64 = 1024 * 1024 * 1024;

fn collect(dir: &Path, root: &Path, out: &mut Vec<(String, PathBuf)>, total: &mut u64) -> Result<(), String> {
    let entries = std::fs::read_dir(dir).map_err(|e| e.to_string())?;
    for e in entries.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || name == "target" || name == "dist" || name == "node_modules" {
            continue;
        }
        let meta = match e.metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };
        if meta.is_dir() {
            collect(&p, root, out, total)?;
        } else if meta.is_file() {
            let ext = p.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
            if ["exe", "db-journal"].contains(&ext.as_str()) {
                continue;
            }
            *total += meta.len();
            if *total > MAX_TOTAL {
                return Err("The program's folder is bigger than 1 GB. Put the program in its own folder.".into());
            }
            let rel = p.strip_prefix(root).unwrap_or(&p).to_string_lossy().replace('\\', "/");
            out.push((rel, p));
        }
    }
    Ok(())
}

fn runtime_for(target: Option<&str>) -> Result<Vec<u8>, String> {
    let here = std::env::consts::OS;
    let want = match target {
        None => here.to_string(),
        Some("windows") | Some("win") => "windows".into(),
        Some("mac") | Some("macos") | Some("osx") => "macos".into(),
        Some("linux") => "linux".into(),
        Some(o) => return Err(format!("I can build for windows, mac, linux or web, not '{}'", o)),
    };
    if want == here {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let mut bytes = std::fs::read(&exe).map_err(|e| e.to_string())?;
        // if this runtime already carries a program, cut it off
        if let Some(start) = payload_start(&bytes) {
            bytes.truncate(start as usize);
        }
        return Ok(bytes);
    }
    let asset = match want.as_str() {
        "windows" => "plain-windows-x64.exe",
        "macos" => "plain-macos-runtime",
        _ => "plain-linux-x64",
    };
    let url = format!("https://github.com/Imshad18/plain/releases/latest/download/{}", asset);
    println!("Downloading the {} runtime ...", want);
    let resp = crate::web::agent(&url).get(&url).call().map_err(|e| format!("I couldn't download the {} runtime: {}", want, e))?;
    let mut b = Vec::new();
    resp.into_reader().take(256 * 1024 * 1024).read_to_end(&mut b).map_err(|e| e.to_string())?;
    Ok(b)
}

fn payload_start(bytes: &[u8]) -> Option<u64> {
    if bytes.len() < 16 || &bytes[bytes.len() - 8..] != MAGIC {
        return None;
    }
    let n = bytes.len();
    let start = u64::from_le_bytes(bytes[n - 16..n - 8].try_into().ok()?);
    if start as usize > n - 16 {
        return None;
    }
    Some(start)
}

pub fn build(script: &str, args: &[String]) -> i32 {
    let script_path = PathBuf::from(script);
    if !script_path.exists() {
        eprintln!("I can't find \"{}\"", script);
        return 1;
    }
    // check it parses before packing
    if let Ok(src) = std::fs::read_to_string(&script_path) {
        let base = script_path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
        let mut known = std::collections::HashSet::new();
        crate::packages::imported_names(if base.as_os_str().is_empty() { Path::new(".") } else { &base }, &src, 0, &mut known);
        if let Err((line, msg)) = crate::parser::parse_program_with(&src, &known) {
            eprintln!("Line {}: {}", line, msg);
            eprintln!("Fix this before building.");
            return 1;
        }
    }
    let mut target = None;
    let mut out_name = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--for" | "for" => {
                target = args.get(i + 1).cloned();
                i += 1;
            }
            "--name" | "--out" | "-o" | "as" => {
                out_name = args.get(i + 1).cloned();
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }
    let root = script_path.parent().map(|p| p.to_path_buf()).filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| PathBuf::from("."));
    let root = root.canonicalize().unwrap_or(root);
    let mut files = Vec::new();
    let mut total = 0;
    if let Err(e) = collect(&root, &root, &mut files, &mut total) {
        eprintln!("{}", e);
        return 1;
    }
    let main_rel = script_path.canonicalize().ok().and_then(|p| p.strip_prefix(&root).ok().map(|r| r.to_string_lossy().replace('\\', "/"))).unwrap_or_else(|| script.to_string());

    if matches!(target.as_deref(), Some("web") | Some("browser")) {
        return build_web(&script_path, &main_rel, &files, out_name);
    }
    let mut runtime = match runtime_for(target.as_deref()) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("{}", e);
            return 1;
        }
    };
    let start = runtime.len() as u64;
    let mut packed = Vec::new();
    for (rel, p) in &files {
        match std::fs::read(p) {
            Ok(d) => packed.push((rel.clone(), d)),
            Err(e) => {
                eprintln!("I couldn't read {}: {}", p.display(), e);
                return 1;
            }
        }
    }
    let pack = crate::platform::make_pack(&main_rel, &packed);
    runtime.extend_from_slice(&pack);
    runtime.extend_from_slice(&start.to_le_bytes());
    runtime.extend_from_slice(MAGIC);

    let os = target.clone().unwrap_or_else(|| std::env::consts::OS.to_string());
    let stem = script_path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "app".into());
    let mut name = out_name.unwrap_or(stem);
    if (os == "windows" || os == "win") && !name.ends_with(".exe") {
        name.push_str(".exe");
    }
    let dist = PathBuf::from("dist");
    let _ = std::fs::create_dir_all(&dist);
    let out = dist.join(&name);
    if let Err(e) = std::fs::write(&out, &runtime) {
        eprintln!("I couldn't write {}: {}", out.display(), e);
        return 1;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&out, std::fs::Permissions::from_mode(0o755));
    }
    println!("Built {} ({} files, {:.1} MB)", out.display(), files.len(), runtime.len() as f64 / 1_048_576.0);
    if os == "mac" || os == "macos" {
        println!("On a Mac, run this once before sharing it: codesign -s - {}", name);
    }
    0
}

/// If this program carries a packed Plain program, unpack it and return its main file.
pub fn embedded_program() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let mut f = std::fs::File::open(&exe).ok()?;
    use std::io::{Seek, SeekFrom};
    let len = f.seek(SeekFrom::End(0)).ok()?;
    if len < 16 {
        return None;
    }
    f.seek(SeekFrom::End(-16)).ok()?;
    let mut tail = [0u8; 16];
    f.read_exact(&mut tail).ok()?;
    if &tail[8..] != MAGIC {
        return None;
    }
    let start = u64::from_le_bytes(tail[..8].try_into().ok()?);
    f.seek(SeekFrom::Start(start)).ok()?;
    let mut pack = vec![0u8; (len - 16 - start) as usize];
    f.read_exact(&mut pack).ok()?;

    // unpack into a folder named after the content, so repeat runs reuse it
    let mut h: u64 = 1469598103934665603;
    for b in pack.iter().step_by(97) {
        h = (h ^ *b as u64).wrapping_mul(1099511628211);
    }
    h ^= pack.len() as u64;
    let dir = std::env::temp_dir().join(format!("plain-app-{:016x}", h));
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
    let ready = dir.join(".ready");
    if !ready.exists() {
        for _ in 0..count {
            let nl = rd_u32(&mut pos)? as usize;
            let rel = String::from_utf8_lossy(pack.get(pos..pos + nl)?).to_string();
            pos += nl;
            let dl = u64::from_le_bytes(pack.get(pos..pos + 8)?.try_into().ok()?) as usize;
            pos += 8;
            let data = pack.get(pos..pos + dl)?;
            pos += dl;
            if rel.split('/').any(|s| s == "..") || rel.starts_with('/') {
                continue;
            }
            let p = dir.join(&rel);
            if let Some(parent) = p.parent() {
                std::fs::create_dir_all(parent).ok()?;
            }
            std::fs::write(&p, data).ok()?;
        }
        std::fs::write(&ready, b"ok").ok()?;
    }
    Some(dir.join(main_rel))
}

const WEB_INDEX: &str = include_str!("../web/index.html");
const WEB_GLUE: &str = include_str!("../web/plain-web.js");
const WEB_BUNDLE: &str = include_str!("../web/mq_js_bundle.js");

fn web_runtime() -> Result<Vec<u8>, String> {
    // a plain.wasm next to this program wins (handy for testing), otherwise download it
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for cand in ["plain.wasm", "plain-web.wasm"] {
                if let Ok(b) = std::fs::read(dir.join(cand)) {
                    return Ok(b);
                }
            }
        }
    }
    let url = "https://github.com/Imshad18/plain/releases/latest/download/plain-web.wasm";
    println!("Downloading the web runtime ...");
    let resp = crate::web::agent(url).get(url).call().map_err(|e| format!("I couldn't download the web runtime: {}", e))?;
    let mut b = Vec::new();
    resp.into_reader().take(128 * 1024 * 1024).read_to_end(&mut b).map_err(|e| e.to_string())?;
    Ok(b)
}

fn build_web(script: &Path, main_rel: &str, files: &[(String, PathBuf)], out_name: Option<String>) -> i32 {
    let mut packed = Vec::new();
    for (rel, p) in files {
        match std::fs::read(p) {
            Ok(d) => packed.push((rel.clone(), d)),
            Err(e) => {
                eprintln!("I couldn't read {}: {}", p.display(), e);
                return 1;
            }
        }
    }
    let wasm = match web_runtime() {
        Ok(w) => w,
        Err(e) => {
            eprintln!("{}", e);
            return 1;
        }
    };
    let stem = script.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "app".into());
    let title = out_name.unwrap_or_else(|| stem.clone());
    let dir = PathBuf::from("dist").join(format!("{}-web", stem));
    if let Err(e) = std::fs::create_dir_all(&dir) {
        eprintln!("I couldn't make {}: {}", dir.display(), e);
        return 1;
    }
    let title_html = title.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let writes: Vec<(&str, Vec<u8>)> = vec![
        ("index.html", WEB_INDEX.replace("{{TITLE}}", &title_html).into_bytes()),
        ("plain-web.js", WEB_GLUE.as_bytes().to_vec()),
        ("mq_js_bundle.js", WEB_BUNDLE.as_bytes().to_vec()),
        ("plain.wasm", wasm),
        ("program.pack", crate::platform::make_pack(main_rel, &packed)),
    ];
    for (name, data) in writes {
        if let Err(e) = std::fs::write(dir.join(name), data) {
            eprintln!("I couldn't write {}: {}", name, e);
            return 1;
        }
    }
    println!("Built {} for the web.", dir.display());
    println!("Try it here with: plain serve {}", dir.display());
    println!("To share it, upload the whole folder to any website host (GitHub Pages, itch.io, Netlify).");
    0
}
