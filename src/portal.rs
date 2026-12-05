use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::io::FromRawFd;
use std::os::unix::io::OwnedFd;
use std::path::{Path, PathBuf};

use gtk::gio;
use gtk::gio::prelude::*;
use gtk::glib;

const PORTAL_BUS: &str = "org.freedesktop.portal.Documents";
const PORTAL_PATH: &str = "/org/freedesktop/portal/documents";
const PORTAL_IFACE: &str = "org.freedesktop.portal.Documents";

fn open_path_fd(path: &Path) -> Result<OwnedFd, String> {
    let c_path = CString::new(path.as_os_str().as_bytes())
        .map_err(|_| format!("Invalid path with NUL byte: {}", path.display()))?;
    // SAFETY: libc::open with a valid NUL-terminated path and flags.
    let fd = unsafe { libc::open(c_path.as_ptr(), libc::O_PATH | libc::O_CLOEXEC) };
    if fd < 0 {
        let err = std::io::Error::last_os_error();
        return Err(format!("Failed to open {}: {err}", path.display()));
    }
    // SAFETY: fd is a freshly opened valid file descriptor.
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}

fn get_mount_point(conn: &gio::DBusConnection) -> Result<PathBuf, String> {
    let reply = conn
        .call_sync(
            Some(PORTAL_BUS),
            PORTAL_PATH,
            PORTAL_IFACE,
            "GetMountPoint",
            None,
            Some(glib::VariantTy::new("(ay)").unwrap()),
            gio::DBusCallFlags::NONE,
            3000,
            gio::Cancellable::NONE,
        )
        .map_err(|e| format!("Documents.GetMountPoint failed: {e}"))?;

    let (bytes,): (Vec<u8>,) = reply
        .get()
        .ok_or_else(|| "Unexpected GetMountPoint reply".to_string())?;
    let trimmed = bytes.split(|&b| b == 0).next().unwrap_or(&bytes);
    Ok(PathBuf::from(std::ffi::OsStr::from_bytes(trimmed)))
}

/// Exports files through xdg-document-portal and grants read access to the specified
/// Flatpak application IDs so sandboxed apps (Slack, Karere/WhatsApp, Telegram, etc.)
/// can read the returned `/run/user/<uid>/doc/<id>/<filename>` paths directly on paste.
pub fn export_files_for_apps(
    paths: &[PathBuf],
    flatpak_app_ids: &[String],
) -> Result<Vec<PathBuf>, String> {
    let conn = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE)
        .map_err(|e| format!("Session D-Bus error: {e}"))?;
    let mount_point = get_mount_point(&conn)?;

    let mut exported = Vec::with_capacity(paths.len());
    for path in paths {
        let fd = open_path_fd(path)?;
        let fd_list = gio::UnixFDList::new();
        let idx = fd_list
            .append(&fd)
            .map_err(|e| format!("UnixFDList::append failed: {e}"))?;
        drop(fd);

        let params = (idx, true, false).to_variant();
        let (reply, _) = conn
            .call_with_unix_fd_list_sync(
                Some(PORTAL_BUS),
                PORTAL_PATH,
                PORTAL_IFACE,
                "Add",
                Some(&params),
                Some(glib::VariantTy::new("(s)").unwrap()),
                gio::DBusCallFlags::NONE,
                3000,
                Some(&fd_list),
                gio::Cancellable::NONE,
            )
            .map_err(|e| format!("Documents.Add failed for {}: {e}", path.display()))?;

        let (doc_id,): (String,) = reply
            .get()
            .ok_or_else(|| "Unexpected Documents.Add reply".to_string())?;

        let perms: Vec<&str> = vec!["read"];
        for app_id in flatpak_app_ids {
            if app_id.is_empty() {
                continue;
            }
            let grant_params = (&doc_id, app_id.as_str(), &perms).to_variant();
            let _ = conn.call_sync(
                Some(PORTAL_BUS),
                PORTAL_PATH,
                PORTAL_IFACE,
                "GrantPermissions",
                Some(&grant_params),
                None,
                gio::DBusCallFlags::NONE,
                2000,
                gio::Cancellable::NONE,
            );
        }

        let file_name = path
            .file_name()
            .ok_or_else(|| format!("Path has no file name: {}", path.display()))?;
        exported.push(mount_point.join(&doc_id).join(file_name));
    }

    Ok(exported)
}
