#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]
#![allow(clippy::too_many_arguments)]

mod canvas;
mod config;
mod goo;
mod island;
mod logging;
#[cfg(test)]
mod paint;
mod pulse;
mod rng;
mod savers;
mod spring;
mod tint;
#[cfg(windows)]
mod win;

fn main() {
    #[cfg(windows)]
    win::main();
    #[cfg(not(windows))]
    eprintln!("Wakeisle runs on Windows only for now.");
}
