use std::collections::HashSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use crate::core::{
    resolve_file_from_candidates, DetectedFile, FocusInfo, InstalledApps, ProcSnapshot, ShareFile,
};

pub fn home_dir() -> PathBuf {
    env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

pub fn load_share_file(path: &Path) -> Result<ShareFile, String> {
    let canonical = fs::canonicalize(path)
        .map_err(|e| format!("Cannot access {}: {e}", path.display()))?;
    let meta = fs::metadata(&canonical)
        .map_err(|e| format!("Cannot stat {}: {e}", canonical.display()))?;
    Ok(ShareFile::from_metadata(canonical, meta.len(), meta.is_dir()))
}

pub fn scan_processes() -> Vec<ProcSnapshot> {
    let my_pid = std::process::id();
    let Ok(entries) = fs::read_dir("/proc") else {
        return Vec::new();
    };

    let mut snaps = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Ok(pid) = name.to_string_lossy().parse::<u32>() else {
            continue;
        };
        if pid == my_pid {
            continue;
        }
        let proc_dir = entry.path();
        let Ok(comm_raw) = fs::read_to_string(proc_dir.join("comm")) else {
            continue;
        };
        let comm = comm_raw.trim().to_string();
        let cmdline = match fs::read(proc_dir.join("cmdline")) {
            Ok(bytes) => bytes
                .split(|&b| b == 0)
                .filter(|s| !s.is_empty())
                .map(|s| String::from_utf8_lossy(s).into_owned())
                .collect(),
            Err(_) => Vec::new(),
        };

        let mut open_fds = Vec::new();
        if let Ok(fd_entries) = fs::read_dir(proc_dir.join("fd")) {
            for fd_entry in fd_entries.flatten().take(256) {
                if let Ok(target) = fs::read_link(fd_entry.path()) {
                    let s = target.to_string_lossy();
                    if s.starts_with('/') && !s.ends_with(" (deleted)") {
                        open_fds.push(target);
                    }
                }
            }
        }

        snaps.push(ProcSnapshot {
            pid,
            comm,
            cmdline,
            open_fds,
        });
    }

    snaps
}

pub fn detect_active_file(focus: &FocusInfo) -> Option<DetectedFile> {
    let procs = scan_processes();
    let home = home_dir();
    resolve_file_from_candidates(focus, &procs, &home, |p| p.exists())
}

fn collect_desktop_ids(dir: &Path, out: &mut HashSet<String>, strip_suffix: bool) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if let Some(stem) = name.strip_suffix(".desktop") {
            if strip_suffix {
                out.insert(stem.to_string());
            } else {
                out.insert(name);
            }
        }
    }
}

fn command_in_path(cmd: &str) -> bool {
    let Some(path_var) = env::var_os("PATH") else {
        return false;
    };
    env::split_paths(&path_var).any(|dir| {
        let full = dir.join(cmd);
        full.is_file()
    })
}

pub fn detect_installed_apps() -> InstalledApps {
    let home = home_dir();
    let mut apps = InstalledApps::default();

    collect_desktop_ids(
        Path::new("/var/lib/flatpak/exports/share/applications"),
        &mut apps.flatpaks,
        true,
    );
    collect_desktop_ids(
        &home.join(".local/share/flatpak/exports/share/applications"),
        &mut apps.flatpaks,
        true,
    );
    collect_desktop_ids(
        Path::new("/usr/share/applications"),
        &mut apps.native_desktops,
        false,
    );
    collect_desktop_ids(
        &home.join(".local/share/applications"),
        &mut apps.native_desktops,
        false,
    );

    apps.has_xdg_email = command_in_path("xdg-email");
    apps.has_telegram_native = command_in_path("telegram-desktop");
    apps
}
