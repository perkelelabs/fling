mod core;
mod dispatch;
mod gnome;
mod portal;
mod proc_detect;
mod ui;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use adw::prelude::*;
use gtk::gio;
use gtk::glib;

use crate::core::ShareFile;
use crate::proc_detect::{detect_active_file, detect_installed_apps, load_share_file};
use crate::ui::ShareWindowController;

const APP_ID: &str = "com.perkelelabs.Fling";

#[derive(Debug, Default)]
struct ParsedArgs {
    detect_only: bool,
    screenshot_out: Option<PathBuf>,
    paths: Vec<PathBuf>,
}

fn parse_args(args: &[String], cwd: Option<&PathBuf>) -> ParsedArgs {
    let mut parsed = ParsedArgs::default();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--detect" => parsed.detect_only = true,
            "--screenshot" => {
                if let Some(next) = args.get(i + 1) {
                    parsed.screenshot_out = Some(resolve_relative(next, cwd));
                    i += 1;
                }
            }
            arg if arg.starts_with('-') => {}
            arg => parsed.paths.push(resolve_relative(arg, cwd)),
        }
        i += 1;
    }
    parsed
}

fn resolve_relative(raw: &str, cwd: Option<&PathBuf>) -> PathBuf {
    let p = PathBuf::from(raw);
    if p.is_absolute() {
        p
    } else if let Some(dir) = cwd {
        dir.join(p)
    } else {
        p
    }
}

fn resolve_files_for_invocation(paths: &[PathBuf]) -> Vec<ShareFile> {
    if !paths.is_empty() {
        let mut files = Vec::new();
        for p in paths {
            match load_share_file(p) {
                Ok(sf) => files.push(sf),
                Err(e) => eprintln!("fling: {e}"),
            }
        }
        return files;
    }

    if let Some(focus) = gnome::query_focused_window() {
        if let Some(detected) = detect_active_file(&focus) {
            if let Ok(sf) = load_share_file(&detected.path) {
                return vec![sf];
            }
        }
    }
    Vec::new()
}

fn main() -> glib::ExitCode {
    // Handle --detect purely from CLI without spinning up GTK/Wayland window.
    let raw_args: Vec<String> = std::env::args().collect();
    if raw_args.iter().any(|a| a == "--detect") {
        match gnome::query_focused_window() {
            Some(focus) => {
                println!(
                    "focus: pid={:?} wm_class={:?} title={:?}",
                    focus.pid, focus.wm_class, focus.title
                );
                match detect_active_file(&focus) {
                    Some(d) => println!(
                        "detected: {} (score={}, pid={})",
                        d.path.display(),
                        d.score,
                        d.source_pid
                    ),
                    None => println!("detected: none"),
                }
            }
            None => println!("focus: unavailable"),
        }
        return glib::ExitCode::SUCCESS;
    }

    if raw_args.iter().any(|a| a == "-h" || a == "--help") {
        println!("fling - fast Linux share sheet for GNOME/Wayland");
        println!();
        println!("Usage:");
        println!("  fling                   Detect open file in focused window and share");
        println!("  fling <file> [file...]  Open share sheet for given file(s)");
        println!("  fling --detect          Print detected file from focused window");
        return glib::ExitCode::SUCCESS;
    }

    let app = adw::Application::builder()
        .application_id(APP_ID)
        .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();

    let controller_slot: Rc<RefCell<Option<Rc<ShareWindowController>>>> =
        Rc::new(RefCell::new(None));

    let slot = controller_slot.clone();
    app.connect_command_line(move |app, cmdline| {
        let args: Vec<String> = cmdline
            .arguments()
            .into_iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        let cwd = cmdline.cwd();
        let parsed = parse_args(&args, cwd.as_ref());

        let files = resolve_files_for_invocation(&parsed.paths);

        let ctrl = {
            let mut guard = slot.borrow_mut();
            if let Some(existing) = guard.as_ref() {
                existing.clone()
            } else {
                let apps = detect_installed_apps();
                let created = ShareWindowController::new(app, apps);
                *guard = Some(created.clone());
                created
            }
        };

        ctrl.set_files(files);
        ctrl.show_sheet();

        if let Some(out) = parsed.screenshot_out {
            ctrl.capture_screenshot_and_quit(out);
        }

        0.into()
    });

    app.run()
}
