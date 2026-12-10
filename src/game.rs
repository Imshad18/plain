// Plain game engine: windows, sprites, input, drawing and sound.
use crate::ast::{InputMode, Stmt};
use crate::interp::{Flow, Interp, R};
use crate::value::{color_of, Value};
use macroquad::audio::{load_sound_from_bytes, play_sound, stop_sound, PlaySoundParams, Sound};
use macroquad::prelude::*;
use std::collections::HashMap;
use std::rc::Rc;

pub enum DrawCmd {
    Text(String, f32, f32, f32, [f32; 4]),
    Rect(f32, f32, f32, f32, [f32; 4], bool),
    Circle(f32, f32, f32, [f32; 4], bool),
    Line(f32, f32, f32, f32, f32, [f32; 4]),
    Image(String, f32, f32, f32, f32),
}

pub struct GameState {
    pub window: Option<(String, f32, f32)>,
    pub frame_handlers: Vec<Rc<Vec<Stmt>>>,
    pub timers: Vec<(f64, f64, Rc<Vec<Stmt>>)>,
    pub key_handlers: Vec<(String, Rc<Vec<Stmt>>)>,
    pub mouse_handlers: Vec<Rc<Vec<Stmt>>>,
    pub running: bool,
    pub stopped: bool,
    pub message: Option<String>,
    pub shake: f32,
    pub draws: Vec<DrawCmd>,
    pub background: [f32; 4],
    pub dt: f32,
    pub raw_images: HashMap<String, image::RgbaImage>,
    pub textures: HashMap<String, Texture2D>,
    pub sounds: HashMap<String, Vec<u8>>,
    pub loaded_sounds: HashMap<String, Sound>,
    pub play_queue: Vec<(String, bool)>,
    pub stop_all: bool,
    pub uses_3d: bool,
    pub cam_pos: [f32; 3],
    pub cam_target: [f32; 3],
    pub cam_follow: Option<(Value, [f32; 3])>,
    pub cam_snapped: bool,
    pub models: HashMap<String, crate::scene3d::Model>,
}

impl Default for GameState {
    fn default() -> Self {
        GameState {
            window: None,
            frame_handlers: Vec::new(),
            timers: Vec::new(),
            key_handlers: Vec::new(),
            mouse_handlers: Vec::new(),
            running: false,
            stopped: false,
            message: None,
            shake: 0.0,
            draws: Vec::new(),
            background: [0.06, 0.07, 0.12, 1.0],
            dt: 1.0 / 60.0,
            raw_images: HashMap::new(),
            textures: HashMap::new(),
            sounds: HashMap::new(),
            loaded_sounds: HashMap::new(),
            play_queue: Vec::new(),
            stop_all: false,
            uses_3d: false,
            cam_pos: [0.0, 6.0, -12.0],
            cam_target: [0.0, 0.0, 0.0],
            cam_follow: None,
            cam_snapped: false,
            models: HashMap::new(),
        }
    }
}

fn keycode(name: &str) -> Option<KeyCode> {
    Some(match name {
        "left" => KeyCode::Left,
        "right" => KeyCode::Right,
        "up" => KeyCode::Up,
        "down" => KeyCode::Down,
        "space" | "spacebar" => KeyCode::Space,
        "enter" | "return" => KeyCode::Enter,
        "escape" | "esc" => KeyCode::Escape,
        "tab" => KeyCode::Tab,
        "backspace" => KeyCode::Backspace,
        "shift" => KeyCode::LeftShift,
        "control" | "ctrl" => KeyCode::LeftControl,
        "alt" => KeyCode::LeftAlt,
        "a" => KeyCode::A,
        "b" => KeyCode::B,
        "c" => KeyCode::C,
        "d" => KeyCode::D,
        "e" => KeyCode::E,
        "f" => KeyCode::F,
        "g" => KeyCode::G,
        "h" => KeyCode::H,
        "i" => KeyCode::I,
        "j" => KeyCode::J,
        "k" => KeyCode::K,
        "l" => KeyCode::L,
        "m" => KeyCode::M,
        "n" => KeyCode::N,
        "o" => KeyCode::O,
        "p" => KeyCode::P,
        "q" => KeyCode::Q,
        "r" => KeyCode::R,
        "s" => KeyCode::S,
        "t" => KeyCode::T,
        "u" => KeyCode::U,
        "v" => KeyCode::V,
        "w" => KeyCode::W,
        "x" => KeyCode::X,
        "y" => KeyCode::Y,
        "z" => KeyCode::Z,
        "0" | "zero" => KeyCode::Key0,
        "1" | "one" => KeyCode::Key1,
        "2" | "two" => KeyCode::Key2,
        "3" | "three" => KeyCode::Key3,
        "4" | "four" => KeyCode::Key4,
        "5" | "five" => KeyCode::Key5,
        "6" | "six" => KeyCode::Key6,
        "7" | "seven" => KeyCode::Key7,
        "8" | "eight" => KeyCode::Key8,
        "9" | "nine" => KeyCode::Key9,
        _ => return None,
    })
}

fn col(c: [f32; 4]) -> Color {
    Color::new(c[0], c[1], c[2], c[3])
}

impl GameState {
    pub fn size(&self) -> (f32, f32) {
        if self.running {
            (screen_width(), screen_height())
        } else {
            self.window.as_ref().map(|w| (w.1, w.2)).unwrap_or((800.0, 600.0))
        }
    }
    pub fn key(&self, k: &str, m: InputMode) -> bool {
        if !self.running {
            return false;
        }
        let Some(code) = keycode(k) else { return false };
        match m {
            InputMode::Held => is_key_down(code),
            InputMode::Pressed => is_key_pressed(code),
            InputMode::Released => is_key_released(code),
        }
    }
    pub fn mouse(&self, m: InputMode) -> bool {
        if !self.running {
            return false;
        }
        match m {
            InputMode::Held => is_mouse_button_down(MouseButton::Left),
            InputMode::Pressed => is_mouse_button_pressed(MouseButton::Left),
            InputMode::Released => is_mouse_button_released(MouseButton::Left),
        }
    }
    pub fn mouse_pos(&self) -> (f32, f32) {
        if !self.running {
            return (0.0, 0.0);
        }
        mouse_position()
    }
    pub fn preload_image(&mut self, path: &str, img: image::RgbaImage) {
        self.raw_images.insert(path.to_string(), img);
    }
    pub fn preload_sound(&mut self, path: &str, bytes: Vec<u8>) {
        self.sounds.insert(path.to_string(), bytes);
    }
    fn texture(&mut self, path: &str) -> Option<Texture2D> {
        if let Some(t) = self.textures.get(path) {
            return Some(t.clone());
        }
        let img = self.raw_images.get(path)?;
        let t = Texture2D::from_rgba8(img.width() as u16, img.height() as u16, img.as_raw());
        t.set_filter(FilterMode::Linear);
        self.textures.insert(path.to_string(), t.clone());
        Some(t)
    }
}

fn run_handler(it: &mut Interp, b: &Rc<Vec<Stmt>>) -> R<()> {
    match it.exec_block(b) {
        Err(Flow::Break) | Err(Flow::Continue) | Err(Flow::Return(_)) => Ok(()),
        r => r,
    }
}

/// Run timers and every-frame blocks once. Used by games and apps.
pub fn tick(it: &mut Interp, with_input: bool) -> R<()> {
    let dt = it.game.dt as f64;
    if with_input {
        let keys = it.game.key_handlers.clone();
        for (k, b) in keys {
            if it.game.key(&k, InputMode::Pressed) {
                run_handler(it, &b)?;
            }
        }
        if it.game.mouse(InputMode::Pressed) {
            let hs = it.game.mouse_handlers.clone();
            for b in hs {
                run_handler(it, &b)?;
            }
        }
    }
    if it.game.stopped {
        return Ok(());
    }
    for idx in 0..it.game.timers.len() {
        if idx >= it.game.timers.len() {
            break;
        }
        it.game.timers[idx].1 -= dt;
        let mut fires = 0;
        while it.game.timers[idx].1 <= 0.0 && fires < 5 {
            it.game.timers[idx].1 += it.game.timers[idx].0;
            fires += 1;
            let b = it.game.timers[idx].2.clone();
            run_handler(it, &b)?;
            if it.game.stopped {
                return Ok(());
            }
        }
    }
    let hs = it.game.frame_handlers.clone();
    for b in hs {
        run_handler(it, &b)?;
        if it.game.stopped {
            break;
        }
    }
    if with_input && !it.game.stopped {
        let objs = it.collect_sprites();
        crate::scene3d::physics_step(it, &objs);
    }
    Ok(())
}

#[cfg(feature = "desktop")]
pub fn run(it: Interp) {
    let (title, w, h) = it.game.window.clone().unwrap_or(("Plain".into(), 800.0, 600.0));
    let conf = Conf {
        window_title: title,
        window_width: w as i32,
        window_height: h as i32,
        high_dpi: false,
        sample_count: 4,
        window_resizable: true,
        ..Default::default()
    };
    macroquad::Window::from_config(conf, game_loop(it));
}

pub async fn game_loop(mut it: Interp) {
    it.game.running = true;
    let mut error: Option<String> = None;
    let mut first = true;
    let mut frame_no: u32 = 0;
    loop {
        // load any sounds that arrived
        let pending: Vec<(String, Vec<u8>)> = it
            .game
            .sounds
            .iter()
            .filter(|(p, _)| !it.game.loaded_sounds.contains_key(*p))
            .map(|(p, b)| (p.clone(), b.clone()))
            .collect();
        for (p, bytes) in pending {
            match load_sound_from_bytes(&bytes).await {
                Ok(s) => {
                    it.game.loaded_sounds.insert(p, s);
                }
                Err(_) => {
                    it.game.sounds.remove(&p);
                    eprintln!("Plain: couldn't play the sound {}", p);
                }
            }
        }

        it.game.dt = if first { 1.0 / 60.0 } else { get_frame_time().min(0.1) };
        first = false;
        if error.is_none() {
            if !it.game.stopped {
                it.game.draws.clear();
            }
            match tick(&mut it, true) {
                Ok(()) => {}
                Err(Flow::Quit) => break,
                Err(Flow::Err(e)) => {
                    let msg = format!("Line {}: {}", e.line, e.msg);
                    eprintln!("Error on {}", msg);
                    error = Some(msg);
                }
                Err(_) => {}
            }
        }

        render(&mut it, &error);

        if it.game.stop_all {
            for s in it.game.loaded_sounds.values() {
                stop_sound(s);
            }
            it.game.stop_all = false;
        }
        let queue: Vec<(String, bool)> = it.game.play_queue.drain(..).collect();
        for (p, looped) in queue {
            if let Some(s) = it.game.loaded_sounds.get(&p) {
                play_sound(s, PlaySoundParams { looped, volume: 1.0 });
            }
        }
        // PLAIN_SCREENSHOT=file.png saves one frame and closes (used for docs and tests)
        frame_no += 1;
        if let Ok(path) = std::env::var("PLAIN_SCREENSHOT") {
            let at: u32 = std::env::var("PLAIN_SCREENSHOT_FRAME").ok().and_then(|s| s.parse().ok()).unwrap_or(90);
            if frame_no >= at {
                get_screen_data().export_png(&path);
                break;
            }
        }
        next_frame().await;
    }
}

fn render(it: &mut Interp, error: &Option<String>) {
    clear_background(col(it.game.background));
    let (ox, oy) = if it.game.shake > 0.0 {
        it.game.shake -= it.game.dt;
        let s = 8.0 * (it.game.shake / 0.35).max(0.0);
        (rand::gen_range(-s, s), rand::gen_range(-s, s))
    } else {
        (0.0, 0.0)
    };

    let all = it.collect_sprites();
    if it.game.uses_3d {
        let objs: Vec<Value> = all.iter().filter(|o| o.is_kind("object3d")).cloned().collect();
        crate::scene3d::render(it, &objs);
    }
    for s in all.into_iter().filter(|o| o.is_kind("sprite")) {
        if !s.get("visible").truthy() {
            continue;
        }
        let (x, y, w, h) = (s.getf("x") as f32 + ox, s.getf("y") as f32 + oy, s.getf("width") as f32, s.getf("height") as f32);
        let rot = (s.getf("rotation") as f32).to_radians();
        let mut c = color_of(&s.get("color")).unwrap_or([1.0; 4]);
        if let Some(op) = s.get("opacity").num() {
            c[3] *= op as f32;
        }
        let img = s.get("image");
        if img.is_kind("image") {
            let path = img.get("path").to_string();
            if let Some(t) = it.game.texture(&path) {
                draw_texture_ex(
                    &t,
                    x,
                    y,
                    col(c),
                    DrawTextureParams {
                        dest_size: Some(vec2(w, h)),
                        rotation: rot,
                        flip_x: s.get("flipped").truthy(),
                        ..Default::default()
                    },
                );
                continue;
            }
        }
        if s.get("shape").to_string() == "circle" {
            draw_circle(x + w / 2.0, y + h / 2.0, w.min(h) / 2.0, col(c));
        } else {
            draw_rectangle_ex(x + w / 2.0, y + h / 2.0, w, h, DrawRectangleParams { offset: vec2(0.5, 0.5), rotation: rot, color: col(c) });
        }
        if let Value::Text(label) = s.get("label") {
            let size = 18.0;
            let m = measure_text(&label, None, size as u16, 1.0);
            draw_text(&label, x + w / 2.0 - m.width / 2.0, y - 6.0, size, WHITE);
        }
    }

    let draws: Vec<DrawCmd> = std::mem::take(&mut it.game.draws);
    for d in &draws {
        match d {
            DrawCmd::Text(t, x, y, s, c) => {
                let mut yy = *y + s * 0.75 + oy;
                for line in t.lines() {
                    draw_text(line, x + ox, yy, *s, col(*c));
                    yy += s * 1.15;
                }
            }
            DrawCmd::Rect(x, y, w, h, c, outline) => {
                if *outline {
                    draw_rectangle_lines(x + ox, y + oy, *w, *h, 2.0, col(*c));
                } else {
                    draw_rectangle(x + ox, y + oy, *w, *h, col(*c));
                }
            }
            DrawCmd::Circle(x, y, r, c, outline) => {
                if *outline {
                    draw_circle_lines(x + ox, y + oy, *r, 2.0, col(*c));
                } else {
                    draw_circle(x + ox, y + oy, *r, col(*c));
                }
            }
            DrawCmd::Line(a, b, c2, d2, t, c) => draw_line(a + ox, b + oy, c2 + ox, d2 + oy, *t, col(*c)),
            DrawCmd::Image(p, x, y, w, h) => {
                if let Some(t) = it.game.texture(p) {
                    draw_texture_ex(&t, x + ox, y + oy, WHITE, DrawTextureParams { dest_size: Some(vec2(*w, *h)), ..Default::default() });
                }
            }
        }
    }
    it.game.draws = draws;

    let (sw, sh) = (screen_width(), screen_height());
    if let Some(msg) = &it.game.message {
        let lines: Vec<&str> = msg.lines().collect();
        let size = 36.0;
        let total = lines.len() as f32 * size * 1.2;
        draw_rectangle(0.0, sh / 2.0 - total / 2.0 - 24.0, sw, total + 48.0, Color::new(0.0, 0.0, 0.0, 0.7));
        for (i, l) in lines.iter().enumerate() {
            let m = measure_text(l, None, size as u16, 1.0);
            draw_text(l, sw / 2.0 - m.width / 2.0, sh / 2.0 - total / 2.0 + size * 0.9 + i as f32 * size * 1.2, size, WHITE);
        }
    }
    if let Some(e) = error {
        draw_rectangle(0.0, 0.0, sw, 70.0, Color::new(0.6, 0.05, 0.1, 0.92));
        draw_text("Your program hit an error:", 14.0, 26.0, 22.0, WHITE);
        draw_text(e, 14.0, 54.0, 20.0, WHITE);
    }
}
