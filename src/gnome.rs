use std::path::PathBuf;

use gtk::gio;
use gtk::gio::prelude::*;
use gtk::glib;

use crate::core::{path_to_file_uri, FocusInfo};

pub fn query_focused_window() -> Option<FocusInfo> {
    let conn = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).ok()?;

    // Primary: Fling's own GNOME Shell extension (includes exact PID).
    if let Ok(reply) = conn.call_sync(
        Some("org.gnome.Shell"),
        "/com/perkelelabs/Fling",
        "com.perkelelabs.Fling",
        "FocusedWindow",
        None,
        Some(glib::VariantTy::new("(uss)").unwrap()),
        gio::DBusCallFlags::NONE,
        1000,
        gio::Cancellable::NONE,
    ) {
        if let Some((pid, wm_class, title)) = reply.get::<(u32, String, String)>() {
            if !wm_class.is_empty() || pid > 0 {
                return Some(FocusInfo {
                    pid: if pid > 0 { Some(pid) } else { None },
                    wm_class,
                    title,
                });
            }
        }
    }

    // Fallback: lnxmac GNOME Shell extension (already enabled on host).
    if let Ok(reply) = conn.call_sync(
        Some("org.gnome.Shell"),
        "/io/github/matti/Lnxmac",
        "io.github.matti.Lnxmac",
        "FocusedWindow",
        None,
        Some(glib::VariantTy::new("(ss)").unwrap()),
        gio::DBusCallFlags::NONE,
        1000,
        gio::Cancellable::NONE,
    ) {
        if let Some((wm_class, title)) = reply.get::<(String, String)>() {
            if !wm_class.is_empty() {
                return Some(FocusInfo {
                    pid: None,
                    wm_class,
                    title,
                });
            }
        }
    }

    None
}

pub fn activate_app(desktop_id: &str) -> bool {
    if let Ok(conn) = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE) {
        for (path, iface) in [
            ("/com/perkelelabs/Fling", "com.perkelelabs.Fling"),
            (
                "/pet/repo/Petlauncher/Extension",
                "pet.repo.Petlauncher.Extension",
            ),
        ] {
            let params = (desktop_id,).to_variant();
            if let Ok(reply) = conn.call_sync(
                Some("org.gnome.Shell"),
                path,
                iface,
                "ActivateApp",
                Some(&params),
                Some(glib::VariantTy::new("(b)").unwrap()),
                gio::DBusCallFlags::NONE,
                1500,
                gio::Cancellable::NONE,
            ) {
                if let Some((true,)) = reply.get::<(bool,)>() {
                    return true;
                }
            }
        }
    }

    std::process::Command::new("gtk-launch")
        .arg(desktop_id)
        .spawn()
        .is_ok()
}

pub fn reveal_in_files(paths: &[PathBuf]) -> Result<(), String> {
    let conn = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE)
        .map_err(|e| format!("Session D-Bus error: {e}"))?;
    let uris: Vec<String> = paths.iter().map(|p| path_to_file_uri(p)).collect();
    let params = (uris, "").to_variant();
    conn.call_sync(
        Some("org.freedesktop.FileManager1"),
        "/org/freedesktop/FileManager1",
        "org.freedesktop.FileManager1",
        "ShowItems",
        Some(&params),
        None,
        gio::DBusCallFlags::NONE,
        3000,
        gio::Cancellable::NONE,
    )
    .map_err(|e| format!("FileManager1.ShowItems failed: {e}"))?;
    Ok(())
}
