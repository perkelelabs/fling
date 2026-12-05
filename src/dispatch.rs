use std::path::PathBuf;
use std::process::Command;

use gtk::gdk;
use gtk::gio;
use gtk::glib;
use gtk::prelude::*;

use crate::core::{
    build_gnome_copied_files, build_uri_list, InstalledApps, ShareFile, ShareTarget, TargetAction,
};
use crate::{gnome, portal};

#[derive(Debug, Clone)]
pub enum DispatchOutcome {
    Done { message: String },
    KeepClipboardAlive { message: String },
}

fn known_flatpak_grant_ids(apps: &InstalledApps, primary: Option<&str>) -> Vec<String> {
    let mut ids = Vec::new();
    if let Some(p) = primary {
        ids.push(p.to_string());
    }
    for candidate in [
        "com.slack.Slack",
        "io.github.tobagin.karere",
        "org.telegram.desktop",
        "org.signal.Signal",
        "com.discordapp.Discord",
    ] {
        if apps.flatpaks.contains(candidate) && !ids.iter().any(|x| x == candidate) {
            ids.push(candidate.to_string());
        }
    }
    ids
}

fn set_portal_file_clipboard(
    clipboard: &gdk::Clipboard,
    original_paths: &[PathBuf],
    grant_ids: &[String],
) -> Result<bool, String> {
    let (uri_paths, used_portal) = match portal::export_files_for_apps(original_paths, grant_ids) {
        Ok(exported) if !exported.is_empty() => (exported, true),
        _ => (original_paths.to_vec(), false),
    };

    let uri_list = build_uri_list(&uri_paths);
    let gnome_copied = build_gnome_copied_files(&uri_paths);

    // GdkFileList uses application/vnd.portal.filetransfer automatically for GTK4/Flatpak apps.
    let gfiles: Vec<gio::File> = original_paths
        .iter()
        .map(|p| gio::File::for_path(p))
        .collect();
    let file_list = gdk::FileList::from_array(&gfiles);

    // Combine GdkFileList (native portal filetransfer) with explicit portal-backed
    // text/uri-list and x-special/gnome-copied-files for Electron/Chromium/Qt Flatpaks.
    let providers = [
        gdk::ContentProvider::for_bytes(
            "x-special/gnome-copied-files",
            &glib::Bytes::from(gnome_copied.as_bytes()),
        ),
        gdk::ContentProvider::for_bytes("text/uri-list", &glib::Bytes::from(uri_list.as_bytes())),
        gdk::ContentProvider::for_value(&file_list.to_value()),
    ];

    let union = gdk::ContentProvider::new_union(&providers);
    clipboard
        .set_content(Some(&union))
        .map_err(|e| format!("Clipboard set_content failed: {e}"))?;
    Ok(used_portal)
}

pub fn dispatch_target(
    target: &ShareTarget,
    files: &[ShareFile],
    apps: &InstalledApps,
    clipboard: &gdk::Clipboard,
) -> Result<DispatchOutcome, String> {
    if files.is_empty() {
        return Err("No file selected".to_string());
    }
    let paths: Vec<PathBuf> = files.iter().map(|f| f.path.clone()).collect();

    match &target.action {
        TargetAction::TelegramDirect { use_flatpak } => {
            if *use_flatpak {
                let mut cmd = Command::new("flatpak");
                cmd.args([
                    "run",
                    "--file-forwarding",
                    "org.telegram.desktop",
                    "--",
                    "-sendpath",
                    "@@",
                ]);
                for p in &paths {
                    cmd.arg(p);
                }
                cmd.arg("@@");
                cmd.spawn()
                    .map_err(|e| format!("Failed to launch Telegram Flatpak: {e}"))?;
            } else {
                let mut cmd = Command::new("telegram-desktop");
                cmd.arg("-sendpath");
                for p in &paths {
                    cmd.arg(p);
                }
                cmd.spawn()
                    .map_err(|e| format!("Failed to launch telegram-desktop: {e}"))?;
            }

            // Focus Telegram window cleanly after a brief tick so the send dialog is visible.
            glib::timeout_add_local_once(std::time::Duration::from_millis(250), || {
                gnome::activate_app("org.telegram.desktop.desktop");
            });

            Ok(DispatchOutcome::Done {
                message: "Sent to Telegram - pick a chat".to_string(),
            })
        }

        TargetAction::PortalCopyAndFocus {
            desktop_id,
            flatpak_app_id,
            app_label,
        } => {
            let grant_ids = known_flatpak_grant_ids(apps, flatpak_app_id.as_deref());
            set_portal_file_clipboard(clipboard, &paths, &grant_ids)?;
            let desktop = desktop_id.clone();
            glib::timeout_add_local_once(std::time::Duration::from_millis(60), move || {
                gnome::activate_app(&desktop);
            });
            Ok(DispatchOutcome::KeepClipboardAlive {
                message: format!("Copied for {app_label} - press Cmd+V"),
            })
        }

        TargetAction::CopyFile => {
            let grant_ids = known_flatpak_grant_ids(apps, None);
            set_portal_file_clipboard(clipboard, &paths, &grant_ids)?;
            Ok(DispatchOutcome::KeepClipboardAlive {
                message: "File copied to clipboard - press Cmd+V".to_string(),
            })
        }

        TargetAction::RevealInFiles => {
            gnome::reveal_in_files(&paths)?;
            Ok(DispatchOutcome::Done {
                message: "Revealed in Files".to_string(),
            })
        }

        TargetAction::CopyPath => {
            let joined = paths
                .iter()
                .map(|p| p.to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("\n");
            clipboard.set_text(&joined);
            Ok(DispatchOutcome::KeepClipboardAlive {
                message: "Path copied to clipboard".to_string(),
            })
        }

        TargetAction::Email => {
            let mut cmd = Command::new("xdg-email");
            for p in &paths {
                cmd.arg("--attach").arg(p);
            }
            cmd.spawn()
                .map_err(|e| format!("Failed to launch xdg-email: {e}"))?;
            Ok(DispatchOutcome::Done {
                message: "Opened email composer".to_string(),
            })
        }
    }
}
