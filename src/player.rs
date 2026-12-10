// The Plain player: runs one program in a web browser or on a phone.
// The program comes from program.pack (made by `plain build`) or, on the
// website playground, straight from the page.
use crate::interp::{Flow, Interp};
use crate::platform;
use macroquad::prelude::*;
use std::path::{Path, PathBuf};

pub fn conf() -> Conf {
    Conf { window_title: "Plain".into(), window_width: 800, window_height: 600, high_dpi: true, sample_count: 4, ..Default::default() }
}

async fn show(lines: Vec<String>, error: Option<String>) {
    loop {
        clear_background(Color::new(0.07, 0.08, 0.12, 1.0));
        let size = 22.0;
        let mut y = 34.0;
        let max_lines = ((screen_height() - 40.0) / (size * 1.25)).max(1.0) as usize;
        let start = lines.len().saturating_sub(max_lines.saturating_sub(if error.is_some() { 3 } else { 0 }));
        for l in &lines[start..] {
            draw_text(l, 16.0, y, size, WHITE);
            y += size * 1.25;
        }
        if let Some(e) = &error {
            y += 8.0;
            for (i, part) in wrap(e, ((screen_width() - 32.0) / (size * 0.5)).max(20.0) as usize).iter().enumerate() {
                draw_text(part, 16.0, y + i as f32 * size * 1.25, size, Color::new(1.0, 0.45, 0.5, 1.0));
            }
        }
        next_frame().await;
    }
}

fn wrap(s: &str, width: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for w in s.split_whitespace() {
        if cur.len() + w.len() + 1 > width && !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(w);
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

pub async fn run() {
    let mut main: Option<String> = None;
    // files packed with the program (images, sounds, other .plain files)
    if let Ok(bytes) = macroquad::file::load_file("program.pack").await {
        if let Some((m, files)) = platform::parse_pack(&bytes) {
            for (rel, data) in files {
                platform::add_file(&rel, data);
            }
            main = Some(m);
        }
    }
    // code given by the page (the online playground) takes the place of the main file
    #[cfg(target_arch = "wasm32")]
    if let Some(code) = platform::js_code() {
        platform::add_file("playground.plain", code.into_bytes());
        main = Some("playground.plain".into());
    }
    #[cfg(not(target_arch = "wasm32"))]
    if let Ok(path) = std::env::var("PLAIN_PROGRAM") {
        if let Ok(code) = std::fs::read(&path) {
            platform::add_file("playground.plain", code);
            main = Some("playground.plain".into());
        }
    }
    let Some(main) = main else {
        show(vec!["Plain".into()], Some("No program was found. Make one with: plain build game.plain --for web".into())).await;
        return;
    };
    let src = match platform::read_string(Path::new(&main)) {
        Ok(s) => s,
        Err(e) => {
            show(vec![], Some(format!("I couldn't read {}: {}", main, e))).await;
            return;
        }
    };
    let base = Path::new(&main).parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let mut known = std::collections::HashSet::new();
    crate::packages::imported_names(&base, &src, 0, &mut known);
    let prog = match crate::parser::parse_program_with(&src, &known) {
        Ok(p) => p,
        Err((line, msg)) => {
            show(platform::output(), Some(format!("Problem on line {}: {}", line, msg))).await;
            return;
        }
    };
    let mut it = Interp::new(PathBuf::from(base));
    let r = it.run_program(&prog);
    match r {
        Err(Flow::StartGame) => crate::game::game_loop(it).await,
        Ok(()) | Err(Flow::Quit) | Err(Flow::Return(_)) => {
            if !it.game.frame_handlers.is_empty() || !it.game.timers.is_empty() {
                crate::game::game_loop(it).await;
            } else {
                show(platform::output(), None).await;
            }
        }
        Err(Flow::Err(e)) => show(platform::output(), Some(format!("Problem on line {}: {}", e.line, e.msg))).await,
        Err(Flow::StartApp) => {
            show(platform::output(), Some("Apps with screens run in the desktop version of Plain for now. Games and text programs run here.".into())).await
        }
        Err(Flow::StartServer(_)) => show(platform::output(), Some("Web servers run in the desktop version of Plain.".into())).await,
        Err(_) => show(platform::output(), None).await,
    }
}
