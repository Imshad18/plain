// Plain packages: use other .plain files, and share code through GitHub.
//
//   use "helpers.plain"        a file next to your program
//   use "shapes"               shapes.plain next to your program
//   use "someone/package"      a package from GitHub (installed on first use)
use crate::interp::{Flow, Interp, R};
#[cfg(feature = "desktop")]
use std::io::Read;
use std::path::{Path, PathBuf};

pub fn packages_dir(base: &Path) -> PathBuf {
    base.join("plain_packages")
}

fn package_file(dir: &Path) -> Option<PathBuf> {
    let name = dir.file_name()?.to_string_lossy().to_string();
    for cand in ["main.plain".to_string(), format!("{}.plain", name), "lib.plain".to_string()] {
        let p = dir.join(&cand);
        if p.exists() {
            return Some(p);
        }
    }
    None
}

#[cfg(feature = "desktop")]
fn get(url: &str) -> Result<Vec<u8>, String> {
    let agent = crate::web::agent(url);
    match agent.get(url).set("User-Agent", "Plain/0.2").call() {
        Ok(r) => {
            let mut b = Vec::new();
            r.into_reader().take(256 * 1024 * 1024).read_to_end(&mut b).map_err(|e| e.to_string())?;
            Ok(b)
        }
        Err(ureq::Error::Status(code, _)) => Err(format!("error {}", code)),
        Err(e) => Err(e.to_string()),
    }
}

/// Download a package from GitHub into ./plain_packages/<owner>/<repo>.
/// The package's main file is main.plain (or <repo>.plain). If it has a
/// plain.json with a "files" list, those files are downloaded too.
#[cfg(feature = "desktop")]
pub fn install(base: &Path, spec: &str) -> Result<PathBuf, String> {
    let spec = spec.trim().trim_start_matches("github:").trim_start_matches("https://github.com/").trim_end_matches('/');
    let (owner, rest) = spec.split_once('/').ok_or_else(|| format!("\"{}\" isn't a package name. Use owner/name, like imshad18/colors", spec))?;
    let (repo, branch) = match rest.split_once('@') {
        Some((r, b)) => (r, b.to_string()),
        None => (rest, "HEAD".to_string()),
    };
    let valid = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_alphanumeric() || "-_.".contains(c)) && s != ".." && s != ".";
    if !valid(owner) || !valid(repo) {
        return Err(format!("\"{}\" isn't a valid package name", spec));
    }
    let dir = packages_dir(base).join(owner).join(repo);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let raw = format!("https://raw.githubusercontent.com/{}/{}/{}", owner, repo, branch);
    let mut main_name = None;
    for cand in ["main.plain".to_string(), format!("{}.plain", repo), "lib.plain".to_string()] {
        if let Ok(b) = get(&format!("{}/{}", raw, cand)) {
            std::fs::write(dir.join(&cand), b).map_err(|e| e.to_string())?;
            main_name = Some(cand);
            break;
        }
    }
    let Some(main_name) = main_name else {
        let _ = std::fs::remove_dir_all(&dir);
        return Err(format!("I couldn't find main.plain in github.com/{}/{}", owner, repo));
    };
    // optional extra files listed in plain.json
    if let Ok(b) = get(&format!("{}/plain.json", raw)) {
        let _ = std::fs::write(dir.join("plain.json"), &b);
        if let Ok(crate::value::Value::Map(m)) = crate::value::from_json(&String::from_utf8_lossy(&b)) {
            if let Some(crate::value::Value::List(files)) = m.borrow().get("files") {
                for f in files.borrow().iter() {
                    let f = f.to_string();
                    if f.split('/').any(|s| s == ".." || s.is_empty()) || f.starts_with('/') {
                        continue;
                    }
                    if let Ok(data) = get(&format!("{}/{}", raw, f)) {
                        let p = dir.join(&f);
                        if let Some(parent) = p.parent() {
                            let _ = std::fs::create_dir_all(parent);
                        }
                        let _ = std::fs::write(p, data);
                    }
                }
            }
        }
    }
    Ok(dir.join(main_name))
}

impl Interp {
    pub fn import(&mut self, name: &str) -> R<()> {
        let is_package = name.contains('/') && !name.ends_with(".plain") && !name.starts_with('.');
        let path = if is_package {
            let clean = name.trim_start_matches("github:").split('@').next().unwrap_or(name).to_string();
            let dir = packages_dir(&self.base_dir).join(&clean);
            match package_file(&dir) {
                Some(p) => p,
                None => {
                    #[cfg(feature = "desktop")]
                    {
                        eprintln!("Installing {} ...", name);
                        match install(&self.base_dir, name) {
                            Ok(p) => p,
                            Err(e) => return self.fail(format!("I couldn't install the package \"{}\": {}", name, e)),
                        }
                    }
                    #[cfg(not(feature = "desktop"))]
                    return self.fail(format!("The package \"{}\" isn't included. Build the program with it installed.", name));
                }
            }
        } else if name.ends_with(".plain") {
            self.path(name)
        } else {
            self.path(&format!("{}.plain", name))
        };
        if !crate::platform::exists(&path) {
            return self.fail(format!(
                "I can't find \"{}\". Modules are: game, ui, web, database, 3d. To use your own file, write: use \"{}.plain\"",
                name,
                name.trim_end_matches(".plain")
            ));
        }
        let canon = std::fs::canonicalize(&path).unwrap_or(path.clone());
        if !self.imported.insert(canon.clone()) {
            return Ok(());
        }
        let src = match crate::platform::read_string(&canon) {
            Ok(s) => s,
            Err(e) => return self.fail(format!("I couldn't read \"{}\": {}", name, e)),
        };
        let file = canon.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let mut known = std::collections::HashSet::new();
        imported_names(canon.parent().unwrap_or(Path::new(".")), &src, 0, &mut known);
        let prog = match crate::parser::parse_program_with(&src, &known) {
            Ok(p) => p,
            Err((line, msg)) => return self.fail(format!("In {} on line {}: {}", file, line, msg)),
        };
        let old_base = std::mem::replace(&mut self.base_dir, canon.parent().map(|p| p.to_path_buf()).unwrap_or_default());
        let saved_line = self.line;
        let r = self.run_program(&prog);
        self.base_dir = old_base;
        match r {
            Err(Flow::Err(e)) => {
                self.line = saved_line;
                self.fail(format!("In {} on line {}: {}", file, e.line, e.msg))
            }
            Err(Flow::Return(_)) | Ok(()) => {
                self.line = saved_line;
                Ok(())
            }
            other => other,
        }
    }
}

/// Find the commands defined in files a program brings in with `use`,
/// so the program can call them like built-in commands.
pub fn imported_names(base: &Path, src: &str, depth: usize, out: &mut std::collections::HashSet<String>) {
    if depth > 8 {
        return;
    }
    for line in src.lines() {
        let l = line.trim();
        let lower = l.to_lowercase();
        if !(lower.starts_with("use ") || lower.starts_with("import ")) {
            continue;
        }
        let Some(start) = l.find('"') else { continue };
        let Some(end) = l[start + 1..].find('"') else { continue };
        let name = &l[start + 1..start + 1 + end];
        let path = if name.contains('/') && !name.ends_with(".plain") && !name.starts_with('.') {
            match package_file(&packages_dir(base).join(name.split('@').next().unwrap_or(name))) {
                Some(p) => p,
                None => continue,
            }
        } else if name.ends_with(".plain") {
            base.join(name)
        } else {
            base.join(format!("{}.plain", name))
        };
        let Ok(text) = crate::platform::read_string(&path) else { continue };
        for fl in text.lines() {
            let mut w = fl.split_whitespace();
            if let (Some(first), Some(n)) = (w.next(), w.next()) {
                if first.eq_ignore_ascii_case("to") {
                    out.insert(n.to_lowercase());
                }
            }
        }
        let sub = path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
        imported_names(&sub, &text, depth + 1, out);
    }
}
