//! `phai-rak`, รากไผ่ (Rak Phai): where a disk's room has gone, folder by folder, and the folders
//! not needed deleted. Its window is a Phai Studio form run by phai-app, on Windows and on Phai
//! Desktop; the scanning is phai-rak-core's.
//!
//! - `phai-rak [FOLDER]` the window, scanning FOLDER at once when given.
//! - `--picture OUT.png` draws the window to a PNG instead, after the scan has ended (`--scale 2`;
//!   `--expand N` folders open N deep; `--tick-build` the build folders ticked; `--treemap` shown as a treemap; `--bar-size` the bar column in sizes; `--click X,Y`
//!   clicked first).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod rak;
#[allow(clippy::single_match, dead_code)]
mod rak_ui;

use std::path::{Path, PathBuf};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let after = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1).cloned());
    let has = |flag: &str| args.iter().any(|a| a == flag);
    let valued = ["--picture", "--scale", "--click", "--expand", "--menu"];
    let folder = args.iter().enumerate().find(|(i, a)| !a.starts_with("--") && !(*i > 0 && valued.contains(&args[i - 1].as_str()))).map(|(_, a)| PathBuf::from(a));
    let clicks: Vec<(i32, i32)> = args.windows(2).filter(|w| w[0] == "--click").filter_map(|w| w[1].split_once(',').and_then(|(x, y)| Some((x.trim().parse().ok()?, y.trim().parse().ok()?)))).collect();
    phai_surface::desktop::follow();
    // the window remembers what was chosen (not when drawing a picture: pictures are the same
    // whoever runs them)
    let (mut r, last) = match rak::Rak::settings_path().filter(|_| !has("--picture")) {
        Some(path) => rak::Rak::remembered(path),
        None => (rak::Rak::new(), None),
    };
    if let Some(f) = folder.or(last) {
        r.scan(&f);
    }
    if let Some(out) = after("--picture") {
        use phai_ui::drawn::Program;
        if let Some(scan) = &r.scan {
            while scan.ended().is_none() {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        }
        r.tick();
        if let Some(n) = after("--expand").and_then(|n| n.parse::<u16>().ok()) {
            r.expand(n);
        }
        if has("--tick-build") {
            r.tick_build();
        }
        if has("--bar-size") {
            phai_ui::drawn::Program::menu(&mut r, "bar_size");
        }
        // `--menu ID` (any number): menu items chosen before the picture, e.g. theme_dark
        for id in args.windows(2).filter(|w| w[0] == "--menu").map(|w| w[1].clone()) {
            phai_ui::drawn::Program::menu(&mut r, &id);
        }
        if has("--treemap") {
            r.show_map(true);
        }
        if let Some(s) = after("--scale").and_then(|s| s.parse::<f32>().ok()) {
            phai_ui::drawn::set_scale(s);
        }
        let _ = phai_ui::drawn::picture_scaled(&mut r, None);
        for (x, y) in &clicks {
            phai_ui::drawn::click(&mut r, *x, *y);
            let _ = phai_ui::drawn::picture_scaled(&mut r, None);
        }
        let c = phai_ui::drawn::picture_scaled(&mut r, None);
        if let Err(e) = phai_ui::drawn::save_png(&c, Path::new(&out)) {
            eprintln!("phai-rak: {out}: {e}");
            std::process::exit(1);
        }
        return;
    }
    #[cfg(any(unix, windows))]
    {
        use phai_ui::drawn::Program;
        let title = r.form().title.to_string();
        if let Err(e) = phai_ui::drawn::run(&title, "phai-rak", &mut r) {
            eprintln!("phai-rak: {e}");
            std::process::exit(1);
        }
    }
}
