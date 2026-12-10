// Apps with screens need the desktop program for now. This keeps the same
// shapes so the rest of Plain works the same in browsers and on phones.
use crate::ast::{Stmt, Widget};
use crate::interp::{Interp, R};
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
    pub frame_bg: Option<[f32; 4]>,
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
            frame_bg: None,
        }
    }
}

impl Interp {
    pub fn ui_background(&mut self, c: [f32; 4]) {
        self.app.frame_bg = Some(c);
    }
    pub fn widget(&mut self, _w: &Widget) -> R<()> {
        self.fail("Apps with screens run in the desktop version of Plain for now")
    }
}
