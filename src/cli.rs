// The plain command line program (desktop).
use crate::*;
use interp::{Flow, Interp};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn show_error(src: &str, file: &str, line: usize, msg: &str) {
    eprintln!();
    eprintln!("\x1b[31;1mProblem on line {} of {}\x1b[0m", line, file);
    if let Some(code) = src.lines().nth(line.saturating_sub(1)) {
        eprintln!("\x1b[2m  {:>4} |\x1b[0m {}", line, code.trim_end());
    }
    eprintln!("  {}", msg);
    eprintln!();
}

fn run_file(path: &str) -> i32 {
    let src = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("I couldn't open \"{}\": {}", path, e);
            return 1;
        }
    };
    let name = Path::new(path).file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| path.to_string());
    let base = Path::new(path).parent().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from("."));
    let base = if base.as_os_str().is_empty() { PathBuf::from(".") } else { base };
    let mut known = std::collections::HashSet::new();
    packages::imported_names(&base, &src, 0, &mut known);
    let prog = match parser::parse_program_with(&src, &known) {
        Ok(p) => p,
        Err((line, msg)) => {
            show_error(&src, &name, line, &msg);
            return 1;
        }
    };
    let mut it = Interp::new(base);
    match it.run_program(&prog) {
        Ok(()) => {
            // a program that set up screens or a game but forgot to start it
            if !it.app.screens.is_empty() {
                return start_app(it);
            }
            if !it.web.routes.is_empty() {
                return web::run_server(it, 8080);
            }
            if !it.game.frame_handlers.is_empty() || !it.game.timers.is_empty() && it.game.window.is_some() {
                game::run(it);
            }
            0
        }
        Err(Flow::Quit) => 0,
        Err(Flow::StartGame) => {
            game::run(it);
            0
        }
        Err(Flow::StartApp) => start_app(it),
        Err(Flow::StartServer(port)) => web::run_server(it, port),
        Err(Flow::Err(e)) => {
            show_error(&src, &name, e.line, &e.msg);
            1
        }
        Err(Flow::Break) | Err(Flow::Continue) => {
            eprintln!("'stop' and 'skip' only work inside a loop");
            1
        }
        Err(Flow::Return(_)) => 0,
    }
}

fn start_app(it: Interp) -> i32 {
    match ui::run(it) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("{}", e);
            1
        }
    }
}

fn repl() {
    println!("Plain {} — type English code, or 'help'. Press Ctrl+D to leave.", VERSION);
    let mut it = Interp::new(PathBuf::from("."));
    let stdin = std::io::stdin();
    let mut buf = String::new();
    loop {
        print!("{}", if buf.is_empty() { "> " } else { "... " });
        let _ = std::io::stdout().flush();
        let mut line = String::new();
        if stdin.lock().read_line(&mut line).unwrap_or(0) == 0 {
            println!();
            break;
        }
        if buf.is_empty() && line.trim() == "help" {
            print_help();
            continue;
        }
        if buf.is_empty() && matches!(line.trim(), "quit" | "exit") {
            break;
        }
        buf.push_str(&line);
        let known: std::collections::HashSet<String> =
            it.globals.iter().filter(|(_, v)| matches!(v, value::Value::Func(_))).map(|(k, _)| k.clone()).collect();
        // a lone value: show it
        if buf.lines().count() == 1 {
            if let Some(e) = parser::parse_expression(buf.trim(), &known) {
                match it.eval(&e) {
                    Ok(v) => println!("{}", value::repr(&v, 1)),
                    Err(Flow::Err(e)) => println!("\x1b[31m{}\x1b[0m", e.msg),
                    Err(_) => {}
                }
                buf.clear();
                continue;
            }
        }
        match parser::parse_program_with(&buf, &known) {
            Ok(prog) => {
                buf.clear();
                if let [ast::Stmt { kind: ast::S::Expr(e), .. }] = prog.as_slice() {
                    match it.eval(e) {
                        Ok(value::Value::Nothing) => {}
                        Ok(v) => println!("{}", value::repr(&v, 1)),
                        Err(Flow::Err(e)) => println!("\x1b[31m{}\x1b[0m", e.msg),
                        Err(_) => {}
                    }
                    continue;
                }
                match it.run_program(&prog) {
                    Ok(()) => {}
                    Err(Flow::Err(e)) => println!("\x1b[31m{}\x1b[0m", e.msg),
                    Err(Flow::Quit) => break,
                    Err(Flow::StartGame) | Err(Flow::StartApp) => println!("Windows and games run from a file: plain run yourfile.plain"),
                    Err(_) => {}
                }
            }
            Err((_, msg)) if msg.contains("missing its 'end'") => {}
            Err((_, msg)) => {
                println!("\x1b[31m{}\x1b[0m", msg);
                buf.clear();
            }
        }
    }
}

fn print_help() {
    println!(
        r#"Plain {v}  —  an English-based programming language

Usage:
  plain                    start the interactive prompt
  plain run <file.plain>   run a program
  plain <file.plain>       same as run
  plain new <name>         create a starter program
  plain build <file>       make a program people can run without Plain
                           (add --for windows, mac, linux or web)
  plain install <owner/repo>  get a package from GitHub
  plain serve <folder>     share a folder as a website (try web builds)
  plain check <file>       find problems without running
  plain lsp                language server for code editors
  plain version            show the version

A tiny program:
  set name to "World"
  say "Hello, {{name}}!"

Learn more: https://github.com/Imshad18/plain
"#,
        v = VERSION
    );
}

fn new_project(name: &str) -> i32 {
    let file = if name.ends_with(".plain") { name.to_string() } else { format!("{}.plain", name) };
    if Path::new(&file).exists() {
        eprintln!("\"{}\" already exists", file);
        return 1;
    }
    let starter = r#"# My first Plain program

set name to "friend"
say "Hello, {name}!"

make a list called fruits with "apple", "mango", "banana"
for each fruit in fruits
  say "I like {fruit}"
end
"#;
    match std::fs::write(&file, starter) {
        Ok(()) => {
            println!("Created {}. Run it with: plain run {}", file, file);
            0
        }
        Err(e) => {
            eprintln!("I couldn't create {}: {}", file, e);
            1
        }
    }
}

pub fn main() {
    std::panic::set_hook(Box::new(|info| {
        let msg = info.to_string();
        if msg.contains("PCM") || msg.contains("snd") || msg.contains("audio") {
            eprintln!("Plain: no sound device was found, so sounds are off.");
        } else {
            eprintln!("Plain stopped unexpectedly: {}", msg);
        }
    }));
    // a program made with 'plain build' runs its own packed program
    if let Some(main_file) = bundle::embedded_program() {
        std::process::exit(run_file(&main_file.to_string_lossy()));
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match args.first().map(|s| s.as_str()) {
        Some("check") => match args.get(1) {
            Some(f) => lsp::check_cmd(f, args.iter().any(|a| a == "--json")),
            None => {
                eprintln!("Which file? Try: plain check game.plain");
                1
            }
        },
        Some("lsp") => lsp::run_lsp(),
        Some("serve") => {
            let dir = args.get(1).cloned().unwrap_or_else(|| ".".into());
            let port = args.iter().position(|a| a == "--port").and_then(|i| args.get(i + 1)).and_then(|p| p.parse().ok()).unwrap_or(8000);
            let mut it = Interp::new(PathBuf::from("."));
            it.web.static_dirs.push(PathBuf::from(dir));
            web::run_server(it, port)
        }
        Some("build") | Some("export") => match args.get(1) {
            Some(f) => bundle::build(f, &args[2..]),
            None => {
                eprintln!("Which program? Try: plain build game.plain");
                1
            }
        },
        None => {
            repl();
            0
        }
        Some("run") => match args.get(1) {
            Some(f) => run_file(f),
            None => {
                eprintln!("Which file? Try: plain run game.plain");
                1
            }
        },
        Some("new") => match args.get(1) {
            Some(n) => new_project(n),
            None => {
                eprintln!("What should it be called? Try: plain new hello");
                1
            }
        },
        Some("install") | Some("add") => match args.get(1) {
            Some(spec) => match packages::install(&PathBuf::from("."), spec) {
                Ok(p) => {
                    println!("Installed {} -> {}", spec, p.display());
                    0
                }
                Err(e) => {
                    eprintln!("I couldn't install {}: {}", spec, e);
                    1
                }
            },
            None => {
                eprintln!("Which package? Try: plain install imshad18/colors");
                1
            }
        },
        Some("version") | Some("--version") | Some("-v") => {
            println!("Plain {}", VERSION);
            0
        }
        Some("help") | Some("--help") | Some("-h") => {
            print_help();
            0
        }
        Some(f) => run_file(f),
    };
    std::process::exit(code);
}
