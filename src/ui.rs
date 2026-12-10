// Plain app engine: windows with screens, buttons, inputs and lists.
use crate::ast::{Stmt, Style, Widget};
use crate::interp::{Flow, Interp, R};
use crate::value::{color_of, Value};
use eframe::egui;
use std::collections::HashMap;
use std::rc::Rc;

pub struct AppState {
    pub title: String,
    pub size: (f32, f32),
    pub screens: Vec<(String, Option<String>, Rc<Vec<Stmt>>)>,
    pub current: usize,
    pub dark: Option<bool>,
    pub message: Option<String>,
    pub running: bool,
    pub loose: Vec<Stmt>,
    pub background: Option<[f32; 4]>,
    pub ui_stack: Vec<*mut egui::Ui>,
    pub textures: HashMap<String, egui::TextureHandle>,
    pub error: Option<String>,
    pub frame_bg: Option<[f32; 4]>,
    pub shot_sent: bool,
}

impl Default for AppState {
    fn default() -> Self {
        AppState {
            title: "Plain App".into(),
            size: (480.0, 640.0),
            screens: Vec::new(),
            current: 0,
            dark: None,
            message: None,
            running: false,
            loose: Vec::new(),
            background: None,
            ui_stack: Vec::new(),
            textures: HashMap::new(),
            error: None,
            frame_bg: None,
            shot_sent: false,
        }
    }
}

fn c32(c: [f32; 4]) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied((c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8, (c[3] * 255.0) as u8)
}

fn icon_glyph(name: &str) -> String {
    match name {
        "home" | "house" => "🏠",
        "list" | "tasks" | "menu" => "☰",
        "gear" | "settings" | "cog" => "⚙",
        "star" => "★",
        "heart" | "like" => "♥",
        "user" | "person" | "profile" => "👤",
        "search" | "find" => "🔍",
        "plus" | "add" => "+",
        "chart" | "stats" => "📊",
        "music" | "song" => "🎵",
        "chat" | "message" => "💬",
        "calendar" | "date" => "📅",
        "info" => "ℹ",
        "check" | "done" => "✔",
        other => other,
    }
    .to_string()
}

fn toggle_ui(ui: &mut egui::Ui, on: &mut bool) -> egui::Response {
    let desired = ui.spacing().interact_size.y * egui::vec2(2.0, 1.0);
    let (rect, mut response) = ui.allocate_exact_size(desired, egui::Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    if ui.is_rect_visible(rect) {
        let how_on = ui.ctx().animate_bool(response.id, *on);
        let visuals = ui.style().interact_selectable(&response, *on);
        let rect = rect.expand(visuals.expansion);
        let radius = 0.5 * rect.height();
        ui.painter().rect(rect, radius, visuals.bg_fill, visuals.bg_stroke);
        let x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), how_on);
        ui.painter().circle(egui::pos2(x, rect.center().y), 0.75 * radius, visuals.bg_fill, visuals.fg_stroke);
    }
    response
}

impl Interp {
    #[allow(clippy::mut_from_ref)]
    fn cur_ui<'a>(&self) -> &'a mut egui::Ui {
        // The pointer is pushed by the enclosing egui closure and popped before it returns.
        unsafe { &mut **self.app.ui_stack.last().expect("no ui") }
    }

    pub fn ui_background(&mut self, c: [f32; 4]) {
        self.app.frame_bg = Some(c);
    }

    fn color_opt(&mut self, e: &Option<crate::ast::Expr>) -> R<Option<egui::Color32>> {
        match e {
            Some(e) => {
                let v = self.eval(e)?;
                match color_of(&v) {
                    Some(c) => Ok(Some(c32(c))),
                    None => self.fail(format!("I don't know the color \"{}\"", v)),
                }
            }
            None => Ok(None),
        }
    }

    fn rich(&mut self, text: String, st: &Style, default_size: f32, use_color: bool) -> R<egui::RichText> {
        let mut size = default_size;
        if st.small {
            size *= 0.82;
        }
        if st.large {
            size *= 1.3;
        }
        if let Some(s) = &st.size {
            size = self.eval_num(s, "size")? as f32;
        }
        let mut rt = egui::RichText::new(text).size(size);
        if st.bold {
            rt = rt.strong();
        }
        if st.italic {
            rt = rt.italics();
        }
        if use_color {
            if let Some(c) = self.color_opt(&st.color)? {
                rt = rt.color(c);
            }
        }
        if let Some(e) = &st.strike_when {
            if self.eval(e)?.truthy() {
                rt = rt.strikethrough().weak();
            }
        }
        Ok(rt)
    }

    fn nested(&mut self, b: &[Stmt], f: impl FnOnce(&mut egui::Ui, &mut dyn FnMut(&mut egui::Ui))) -> R<()> {
        let me: *mut Interp = self;
        let mut res: R<()> = Ok(());
        let ui = self.cur_ui();
        f(ui, &mut |inner: &mut egui::Ui| unsafe {
            (*me).app.ui_stack.push(inner as *mut egui::Ui);
            res = (*me).exec_block(b);
            (*me).app.ui_stack.pop();
        });
        res
    }

    fn run_body(&mut self, b: &[Stmt]) -> R<()> {
        match self.exec_block(b) {
            Err(Flow::Break) | Err(Flow::Continue) | Err(Flow::Return(_)) => Ok(()),
            r => r,
        }
    }

    pub fn widget(&mut self, w: &Widget) -> R<()> {
        match w {
            Widget::Title(e, st) => {
                let t = self.eval(e)?.to_string();
                let mut st2 = st.clone();
                st2.bold = true;
                let rt = self.rich(t, &st2, 28.0, true)?;
                self.cur_ui().label(rt);
            }
            Widget::Text(e, st) => {
                let t = self.eval(e)?.to_string();
                let rt = self.rich(t, st, 15.0, true)?;
                self.cur_ui().add(egui::Label::new(rt).wrap());
            }
            Widget::Button(e, st, body) => {
                let t = self.eval(e)?.to_string();
                let fill = self.color_opt(&st.color)?;
                let mut rt = self.rich(t, st, 15.0, false)?;
                if fill.is_some() {
                    rt = rt.color(egui::Color32::WHITE);
                }
                let h = if st.small { 26.0 } else if st.large { 44.0 } else { 34.0 };
                let mut b = egui::Button::new(rt).rounding(8.0).min_size(egui::vec2(0.0, h));
                if let Some(c) = fill {
                    b = b.fill(c);
                }
                if let Some(wd) = &st.width {
                    let wd = self.eval_num(wd, "width")? as f32;
                    b = b.min_size(egui::vec2(wd, h));
                }
                if self.cur_ui().add(b).clicked() {
                    self.run_body(body)?;
                }
            }
            Widget::TextField(t, st, submit) => {
                let cur = self.eval_or_nothing(t)?;
                let cur_s = match &cur {
                    Value::Nothing => String::new(),
                    v => v.to_string(),
                };
                let mut s = cur_s.clone();
                let hint = match &st.placeholder {
                    Some(p) => self.eval(p)?.to_string(),
                    None => String::new(),
                };
                let width = match &st.width {
                    Some(w) => self.eval_num(w, "width")? as f32,
                    None => 260.0,
                };
                let te = egui::TextEdit::singleline(&mut s).hint_text(hint).desired_width(width).margin(egui::vec2(8.0, 6.0));
                let resp = self.cur_ui().add(te);
                if s != cur_s {
                    self.assign(t, Value::text(s))?;
                }
                if let Some(b) = submit {
                    if resp.lost_focus() && self.cur_ui().input(|i| i.key_pressed(egui::Key::Enter)) {
                        self.run_body(b)?;
                        resp.request_focus();
                    }
                }
            }
            Widget::TextArea(t, st) => {
                let cur = self.eval_or_nothing(t)?;
                let cur_s = match &cur {
                    Value::Nothing => String::new(),
                    v => v.to_string(),
                };
                let mut s = cur_s.clone();
                let hint = match &st.placeholder {
                    Some(p) => self.eval(p)?.to_string(),
                    None => String::new(),
                };
                let ui = self.cur_ui();
                let width = ui.available_width();
                ui.add(egui::TextEdit::multiline(&mut s).hint_text(hint).desired_width(width).desired_rows(6));
                if s != cur_s {
                    self.assign(t, Value::text(s))?;
                }
            }
            Widget::Checkbox(label, t, st) => {
                let mut b = self.eval_or_nothing(t)?.truthy();
                let text = match label {
                    Some(l) => self.eval(l)?.to_string(),
                    None => String::new(),
                };
                let rt = self.rich(text, st, 15.0, true)?;
                if self.cur_ui().checkbox(&mut b, rt).changed() {
                    self.assign(t, Value::Bool(b))?;
                }
            }
            Widget::Toggle(label, t, st) => {
                let mut b = self.eval_or_nothing(t)?.truthy();
                let text = self.eval(label)?.to_string();
                let rt = self.rich(text, st, 15.0, true)?;
                let mut changed = false;
                self.cur_ui().horizontal(|ui| {
                    changed = toggle_ui(ui, &mut b).changed();
                    ui.label(rt);
                });
                if changed {
                    self.assign(t, Value::Bool(b))?;
                }
            }
            Widget::Slider(label, a, bb, t, _st) => {
                let lo = self.eval_num(a, "slider")?;
                let hi = self.eval_num(bb, "slider")?;
                let mut v = self.eval_or_nothing(t)?.num().unwrap_or(lo);
                let text = self.eval(label)?.to_string();
                let whole = lo.fract() == 0.0 && hi.fract() == 0.0;
                let mut s = egui::Slider::new(&mut v, lo..=hi).text(text);
                if whole {
                    s = s.integer();
                }
                if self.cur_ui().add(s).changed() {
                    self.assign(t, Value::Num(v))?;
                }
            }
            Widget::Dropdown(label, opts, t, _st) => {
                let label = self.eval(label)?.to_string();
                let options: Vec<String> = match self.eval(opts)? {
                    Value::List(l) => l.borrow().iter().map(|v| v.to_string()).collect(),
                    v => v.to_string().split(',').map(|s| s.trim().to_string()).collect(),
                };
                let cur = match self.eval_or_nothing(t)? {
                    Value::Nothing => "Choose...".to_string(),
                    v => v.to_string(),
                };
                let mut chosen = None;
                egui::ComboBox::from_label(label).selected_text(cur.clone()).show_ui(self.cur_ui(), |ui| {
                    for o in &options {
                        if ui.selectable_label(*o == cur, o).clicked() {
                            chosen = Some(o.clone());
                        }
                    }
                });
                if let Some(c) = chosen {
                    self.assign(t, Value::text(c))?;
                }
            }
            Widget::Row(b, _st) => {
                self.nested(b, |ui, f| {
                    ui.horizontal_wrapped(|ui| f(ui));
                })?;
            }
            Widget::Column(b, _st) => {
                self.nested(b, |ui, f| {
                    ui.vertical(|ui| f(ui));
                })?;
            }
            Widget::Card(b, st) => {
                let ui = self.cur_ui();
                let dark = ui.visuals().dark_mode;
                let default_fill = if dark { egui::Color32::from_rgb(38, 40, 48) } else { egui::Color32::WHITE };
                let fill = self.color_opt(&st.background)?.or(self.color_opt(&st.color)?).unwrap_or(default_fill);
                let stroke = if dark { egui::Color32::from_rgb(58, 60, 70) } else { egui::Color32::from_rgb(226, 228, 234) };
                self.nested(b, |ui, f| {
                    egui::Frame::none()
                        .fill(fill)
                        .rounding(12.0)
                        .stroke(egui::Stroke::new(1.0_f32, stroke))
                        .inner_margin(egui::Margin::same(14.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            f(ui)
                        });
                })?;
                self.cur_ui().add_space(4.0);
            }
            Widget::Scroll(b) => {
                self.nested(b, |ui, f| {
                    egui::ScrollArea::vertical().max_height(300.0).auto_shrink([false, true]).show(ui, |ui| f(ui));
                })?;
            }
            Widget::Spacer(e) => {
                let n = match e {
                    Some(e) => self.eval_num(e, "spacer")? as f32,
                    None => 12.0,
                };
                self.cur_ui().add_space(n);
            }
            Widget::Divider => {
                self.cur_ui().separator();
            }
            Widget::Image(e, size) => {
                let v = self.eval(e)?;
                let path = if v.is_kind("image") { v.get("path").to_string() } else { self.path(&v.to_string()).to_string_lossy().to_string() };
                if !self.app.textures.contains_key(&path) {
                    let img = match crate::platform::load_image(std::path::Path::new(&path)) {
                        Ok(i) => i,
                        Err(e) => return self.fail(format!("I couldn't load the image \"{}\": {}", path, e)),
                    };
                    let ci = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
                    let tex = self.cur_ui().ctx().load_texture(path.clone(), ci, egui::TextureOptions::LINEAR);
                    self.app.textures.insert(path.clone(), tex);
                }
                let tex = self.app.textures[&path].clone();
                let sz = match size {
                    Some((a, b)) => egui::vec2(self.eval_num(a, "width")? as f32, self.eval_num(b, "height")? as f32),
                    None => tex.size_vec2(),
                };
                self.cur_ui().image(egui::load::SizedTexture::new(tex.id(), sz));
            }
            Widget::Progress(e, _st) => {
                let v = self.eval_num(e, "progress")? as f32;
                let v = if v > 1.0 { v / 100.0 } else { v };
                self.cur_ui().add(egui::ProgressBar::new(v.clamp(0.0, 1.0)).show_percentage());
            }
            Widget::Link(a, b) => {
                let t = self.eval(a)?.to_string();
                let u = self.eval(b)?.to_string();
                self.cur_ui().hyperlink_to(t, u);
            }
        }
        Ok(())
    }

    fn eval_or_nothing(&mut self, t: &crate::ast::Expr) -> R<Value> {
        match t {
            crate::ast::Expr::Var(n) => Ok(self.get_var(n).unwrap_or(Value::Nothing)),
            _ => self.eval(t),
        }
    }
}

struct PlainApp {
    it: Interp,
}

fn setup_style(ctx: &egui::Context, dark: bool) {
    ctx.set_visuals(if dark { egui::Visuals::dark() } else { egui::Visuals::light() });
    ctx.style_mut(|s| {
        use egui::{FontFamily, FontId, TextStyle};
        s.text_styles.insert(TextStyle::Body, FontId::new(15.0, FontFamily::Proportional));
        s.text_styles.insert(TextStyle::Button, FontId::new(15.0, FontFamily::Proportional));
        s.text_styles.insert(TextStyle::Heading, FontId::new(26.0, FontFamily::Proportional));
        s.text_styles.insert(TextStyle::Small, FontId::new(12.0, FontFamily::Proportional));
        s.spacing.item_spacing = egui::vec2(10.0, 10.0);
        s.spacing.button_padding = egui::vec2(14.0, 6.0);
        s.spacing.interact_size.y = 26.0;
        s.visuals.widgets.inactive.rounding = egui::Rounding::same(8.0);
        s.visuals.widgets.hovered.rounding = egui::Rounding::same(8.0);
        s.visuals.widgets.active.rounding = egui::Rounding::same(8.0);
        s.visuals.widgets.noninteractive.rounding = egui::Rounding::same(8.0);
    });
}

impl eframe::App for PlainApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let it = &mut self.it;
        let dark = it.app.dark.unwrap_or(false);
        if ctx.style().visuals.dark_mode != dark {
            setup_style(ctx, dark);
        }
        it.game.dt = ctx.input(|i| i.stable_dt).min(0.1);

        // timers and every-frame blocks work in apps too
        if it.app.error.is_none() {
            match crate::game::tick(it, false) {
                Err(Flow::Quit) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                Err(Flow::Err(e)) => it.app.error = Some(format!("Line {}: {}", e.line, e.msg)),
                _ => {}
            }
        }

        if it.app.screens.len() > 1 {
            egui::TopBottomPanel::bottom("plain_tabs").exact_height(52.0).show(ctx, |ui| {
                let n = it.app.screens.len() as f32;
                let w = ui.available_width() / n;
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    for i in 0..it.app.screens.len() {
                        let (title, icon, _) = &it.app.screens[i];
                        let label = match icon {
                            Some(ic) => format!("{}  {}", icon_glyph(ic), title),
                            None => title.clone(),
                        };
                        let selected = it.app.current == i;
                        let mut rt = egui::RichText::new(label).size(15.0);
                        if selected {
                            rt = rt.strong().color(ui.visuals().selection.stroke.color);
                        }
                        let b = egui::Button::new(rt).frame(false).min_size(egui::vec2(w, 44.0));
                        if ui.add(b).clicked() {
                            it.app.current = i;
                        }
                    }
                });
            });
        }

        if let Some(err) = it.app.error.clone() {
            egui::TopBottomPanel::top("plain_error").show(ctx, |ui| {
                ui.colored_label(egui::Color32::from_rgb(220, 40, 60), format!("Your program hit an error. {}", err));
            });
        }

        let bg = it.app.frame_bg.or(it.app.background);
        let mut frame = egui::Frame::central_panel(&ctx.style()).inner_margin(egui::Margin::same(22.0));
        if let Some(c) = bg {
            frame = frame.fill(c32(c));
        }
        egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let body: Rc<Vec<Stmt>> = if it.app.screens.is_empty() {
                    Rc::new(it.app.loose.clone())
                } else {
                    let i = it.app.current.min(it.app.screens.len() - 1);
                    it.app.screens[i].2.clone()
                };
                it.in_ui_frame = true;
                it.app.ui_stack.push(ui as *mut egui::Ui);
                let r = if it.app.error.is_none() { it.exec_block(&body) } else { Ok(()) };
                it.app.ui_stack.pop();
                it.in_ui_frame = false;
                match r {
                    Err(Flow::Err(e)) => it.app.error = Some(format!("Line {}: {}", e.line, e.msg)),
                    Err(Flow::Quit) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                    _ => {}
                }
            });
        });
        // keep the screen background set per frame only
        it.app.frame_bg = None;

        if let Some(msg) = it.app.message.clone() {
            egui::Window::new("Message")
                .title_bar(false)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(msg).size(17.0));
                    ui.add_space(6.0);
                    if ui.add(egui::Button::new("OK").min_size(egui::vec2(80.0, 32.0))).clicked() {
                        it.app.message = None;
                    }
                });
        }

        if let Ok(path) = std::env::var("PLAIN_SCREENSHOT") {
            let n = ctx.cumulative_pass_nr();
            let after: Option<f64> = std::env::var("PLAIN_SCREENSHOT_AFTER").ok().and_then(|s| s.parse().ok());
            let due = match after {
                Some(secs) => crate::platform::now() >= secs && !it.app.shot_sent,
                None => n == 6,
            };
            if due {
                it.app.shot_sent = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
            }
            let shot = ctx.input(|i| {
                i.events.iter().find_map(|e| if let egui::Event::Screenshot { image, .. } = e { Some(image.clone()) } else { None })
            });
            if let Some(img) = shot {
                let buf = image::RgbaImage::from_raw(img.width() as u32, img.height() as u32, img.as_raw().to_vec());
                if let Some(b) = buf {
                    let _ = b.save(&path);
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            ctx.request_repaint();
        }

        if !it.game.timers.is_empty() || !it.game.frame_handlers.is_empty() {
            ctx.request_repaint();
        }
    }
}

pub fn run(mut it: Interp) -> Result<(), String> {
    if it.app.screens.is_empty() && it.app.loose.is_empty() {
        return Err("There's nothing to show. Add a screen with: screen \"Home\" ... end".into());
    }
    it.app.running = true;
    let (w, h) = it.app.size;
    let title = it.app.title.clone();
    let dark = it.app.dark.unwrap_or(false);
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([w, h]).with_title(title.clone()),
        ..Default::default()
    };
    eframe::run_native(
        &title,
        opts,
        Box::new(move |cc| {
            setup_style(&cc.egui_ctx, dark);
            Ok(Box::new(PlainApp { it }))
        }),
    )
    .map_err(|e| e.to_string())
}
