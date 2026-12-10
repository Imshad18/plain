// Plain: an English-based programming language.
// Invented by Mohammad Shadab.
#![cfg_attr(not(feature = "desktop"), allow(dead_code))]

mod ast;
mod builtins;
mod db;
mod game;
mod interp;
mod lexer;
mod packages;
mod parser;
mod platform;
mod scene3d;
mod value;
mod web;

#[cfg(feature = "desktop")]
mod ui;
#[cfg(not(feature = "desktop"))]
#[path = "ui_stub.rs"]
mod ui;

#[cfg(feature = "desktop")]
mod bundle;
#[cfg(feature = "desktop")]
mod cli;
#[cfg(feature = "desktop")]
mod lsp;

#[cfg(not(feature = "desktop"))]
mod player;

#[cfg(feature = "desktop")]
fn main() {
    cli::main();
}

#[cfg(not(feature = "desktop"))]
fn window_conf() -> macroquad::window::Conf {
    player::conf()
}

#[cfg(not(feature = "desktop"))]
#[macroquad::main(window_conf)]
async fn main() {
    player::run().await;
}
