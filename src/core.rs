use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShareFile {
    pub path: PathBuf,
    pub file_name: String,
    pub size_bytes: u64,
    pub is_dir: bool,
}

impl ShareFile {
    pub fn from_metadata(path: PathBuf, size_bytes: u64, is_dir: bool) -> Self {
        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| path.to_string_lossy().into_owned());
        Self {
            path,
            file_name,
            size_bytes,
            is_dir,
        }
    }

    pub fn icon_name(&self) -> &'static str {
        icon_name_for_file(&self.file_name, self.is_dir)
    }

    pub fn size_label(&self) -> String {
        if self.is_dir {
            "Folder".to_string()
        } else {
            format_size(self.size_bytes)
        }
    }

    pub fn kind_label(&self) -> &'static str {
        if self.is_dir {
            return "Folder";
        }
        match extension_lower(&self.file_name).as_deref() {
            Some("pdf") => "PDF Document",
            Some("png" | "jpg" | "jpeg" | "webp" | "gif" | "avif" | "bmp" | "tiff") => "Image",
            Some("svg") => "Vector Image",
            Some("mp4" | "mov" | "mkv" | "webm" | "avi") => "Video",
            Some("mp3" | "wav" | "flac" | "ogg" | "m4a" | "opus") => "Audio",
            Some("zip" | "tar" | "gz" | "xz" | "zst" | "7z" | "rar") => "Archive",
            Some("md" | "txt" | "log" | "json" | "toml" | "yaml" | "yml" | "csv") => "Text File",
            Some("doc" | "docx" | "odt" | "rtf") => "Document",
            Some("xls" | "xlsx" | "ods") => "Spreadsheet",
            Some("ppt" | "pptx" | "odp" | "key") => "Presentation",
            _ => "File",
        }
    }
}

pub fn extension_lower(file_name: &str) -> Option<String> {
    Path::new(file_name)
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
}

pub fn format_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;

    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

pub fn icon_name_for_file(file_name: &str, is_dir: bool) -> &'static str {
    if is_dir {
        return "folder-symbolic";
    }
    match extension_lower(file_name).as_deref() {
        Some("pdf") => "x-office-document-symbolic",
        Some("png" | "jpg" | "jpeg" | "webp" | "gif" | "avif" | "bmp" | "tiff" | "svg") => {
            "image-x-generic-symbolic"
        }
        Some("mp4" | "mov" | "mkv" | "webm" | "avi") => "video-x-generic-symbolic",
        Some("mp3" | "wav" | "flac" | "ogg" | "m4a" | "opus") => "audio-x-generic-symbolic",
        Some("zip" | "tar" | "gz" | "xz" | "zst" | "7z" | "rar") => "package-x-generic-symbolic",
        Some("ppt" | "pptx" | "odp") => "x-office-presentation-symbolic",
        Some("xls" | "xlsx" | "ods" | "csv") => "x-office-spreadsheet-symbolic",
        Some("doc" | "docx" | "odt" | "rtf") => "x-office-document-symbolic",
        _ => "text-x-generic-symbolic",
    }
}

pub fn file_badge_class(file_name: &str, is_dir: bool) -> &'static str {
    if is_dir {
        return "fling-file-icon-folder";
    }
    match extension_lower(file_name).as_deref() {
        Some("pdf") => "fling-file-icon-pdf",
        Some("png" | "jpg" | "jpeg" | "webp" | "gif" | "avif" | "bmp" | "tiff" | "svg") => {
            "fling-file-icon-media"
        }
        Some("mp4" | "mov" | "mkv" | "webm" | "avi") => "fling-file-icon-media",
        _ => "fling-file-icon-default",
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FocusInfo {
    pub pid: Option<u32>,
    pub wm_class: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcSnapshot {
    pub pid: u32,
    pub comm: String,
    pub cmdline: Vec<String>,
    pub open_fds: Vec<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectedFile {
    pub path: PathBuf,
    pub score: i32,
    pub source_pid: u32,
}

pub fn wm_class_process_hints(wm_class: &str) -> Vec<String> {
    let lower = wm_class.to_ascii_lowercase();
    let mut hints = Vec::new();
    if lower.is_empty() {
        return hints;
    }

    if let Some(last) = lower.rsplit('.').next() {
        if !last.is_empty() {
            hints.push(last.to_string());
        }
    }
    if lower.contains("libreoffice") || lower.contains("soffice") {
        hints.push("soffice.bin".to_string());
    }
    if lower.contains("evince") {
        hints.push("evince".to_string());
    }
    if lower.contains("papers") {
        hints.push("papers".to_string());
    }
    if lower.contains("loupe") {
        hints.push("loupe".to_string());
    }
    if lower.contains("eog") {
        hints.push("eog".to_string());
    }
    if lower.contains("powernote") {
        hints.push("powernote".to_string());
    }
    if lower.contains("texteditor") {
        hints.push("gnome-text-editor".to_string());
    }
    if !hints.iter().any(|h| h == &lower) {
        hints.push(lower);
    }
    hints
}

pub fn is_candidate_user_path(path: &Path, home_dir: &Path) -> bool {
    if !path.is_absolute() {
        return false;
    }
    let s = path.to_string_lossy();
    for forbidden_prefix in [
        "/proc/", "/sys/", "/dev/", "/usr/", "/lib/", "/lib64/", "/etc/", "/var/", "/boot/",
        "/snap/",
    ] {
        if s.starts_with(forbidden_prefix) {
            return false;
        }
    }
    if s.starts_with("/run/") && !s.starts_with("/run/media/") {
        return false;
    }

    if let Ok(rel) = path.strip_prefix(home_dir) {
        let rel_str = rel.to_string_lossy();
        for ignored in [
            ".cache/",
            ".config/",
            ".local/share/",
            ".local/state/",
            ".mozilla/",
            ".var/app/",
            ".cargo/",
            ".rustup/",
            ".npm/",
            ".gemini/antigravity-cli/code_tracker/",
            ".git/",
        ] {
            if rel_str.starts_with(ignored) {
                return false;
            }
        }
        if let Some(first) = rel.components().next() {
            let name = first.as_os_str().to_string_lossy();
            if name.starts_with('.') && name != ".gemini" {
                return false;
            }
        }
    }

    let file_name = match path.file_name() {
        Some(n) => n.to_string_lossy(),
        None => return false,
    };
    if file_name.is_empty()
        || file_name.starts_with(".goutputstream")
        || file_name.starts_with(".#")
        || file_name.ends_with('~')
    {
        return false;
    }

    if let Some(ext) = extension_lower(&file_name) {
        if matches!(
            ext.as_str(),
            "so" | "db"
                | "db-shm"
                | "db-wal"
                | "sqlite"
                | "sqlite-shm"
                | "sqlite-wal"
                | "lock"
                | "pid"
                | "sock"
                | "cache"
                | "bin"
                | "gresource"
                | "mo"
                | "ttf"
                | "otf"
                | "woff"
                | "woff2"
                | "icc"
        ) {
            return false;
        }
    }

    true
}

fn is_user_document_ext(path: &Path) -> bool {
    let Some(name) = path.file_name() else {
        return false;
    };
    let Some(ext) = extension_lower(&name.to_string_lossy()) else {
        return false;
    };
    matches!(
        ext.as_str(),
        "pdf"
            | "png"
            | "jpg"
            | "jpeg"
            | "webp"
            | "gif"
            | "svg"
            | "avif"
            | "mp4"
            | "mov"
            | "mkv"
            | "webm"
            | "mp3"
            | "wav"
            | "flac"
            | "m4a"
            | "doc"
            | "docx"
            | "odt"
            | "xls"
            | "xlsx"
            | "ods"
            | "csv"
            | "ppt"
            | "pptx"
            | "odp"
            | "md"
            | "txt"
            | "zip"
            | "gz"
            | "tar"
            | "7z"
            | "html"
            | "epub"
            | "pnote"
    )
}

fn tokenize(s: &str) -> HashSet<String> {
    s.split(|c: char| !c.is_alphanumeric())
        .map(|t| t.to_ascii_lowercase())
        .filter(|t| t.len() >= 3)
        .collect()
}

fn title_match_score(path: &Path, title: &str) -> i32 {
    if title.is_empty() {
        return 0;
    }
    let title_lower = title.to_ascii_lowercase();
    let file_name = path
        .file_name()
        .map(|s| s.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();

    if !file_name.is_empty() && title_lower.contains(&file_name) {
        return 500;
    }
    if stem.len() >= 3 && title_lower.contains(&stem) {
        return 350;
    }

    let title_tokens = tokenize(&title_lower);
    let stem_tokens = tokenize(&stem);
    if title_tokens.is_empty() || stem_tokens.is_empty() {
        return 0;
    }
    let overlap = stem_tokens.intersection(&title_tokens).count() as i32;
    (overlap * 45).min(270)
}

fn process_matches_wm_class(proc_snap: &ProcSnapshot, hints: &[String]) -> bool {
    if hints.is_empty() {
        return false;
    }
    let comm_lower = proc_snap.comm.to_ascii_lowercase();
    let argv0_base = proc_snap
        .cmdline
        .first()
        .and_then(|a| Path::new(a).file_name())
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();

    hints.iter().any(|h| {
        comm_lower == *h
            || argv0_base == *h
            || comm_lower.starts_with(h.as_str())
            || argv0_base.starts_with(h.as_str())
            || (h.len() >= 4 && (comm_lower.contains(h.as_str()) || argv0_base.contains(h.as_str())))
    })
}

pub fn resolve_file_from_candidates<F>(
    focus: &FocusInfo,
    procs: &[ProcSnapshot],
    home_dir: &Path,
    path_exists: F,
) -> Option<DetectedFile>
where
    F: Fn(&Path) -> bool,
{
    let hints = wm_class_process_hints(&focus.wm_class);
    let mut best: Option<DetectedFile> = None;

    let mut consider = |path: PathBuf, base_score: i32, pid: u32| {
        if !is_candidate_user_path(&path, home_dir) || !path_exists(&path) {
            return;
        }
        let mut score = base_score;
        score += title_match_score(&path, &focus.title);
        if is_user_document_ext(&path) {
            score += 80;
        }
        if path.starts_with(home_dir) {
            score += 30;
        }
        let is_better = match &best {
            None => true,
            Some(prev) => score > prev.score || (score == prev.score && pid > prev.source_pid),
        };
        if is_better {
            best = Some(DetectedFile {
                path,
                score,
                source_pid: pid,
            });
        }
    };

    for proc_snap in procs {
        let exact_pid = focus.pid.is_some_and(|p| p == proc_snap.pid);
        let class_match = process_matches_wm_class(proc_snap, &hints);
        if !exact_pid && !class_match {
            continue;
        }
        let proc_bonus = if exact_pid { 1000 } else { 200 };

        for arg in proc_snap.cmdline.iter().skip(1) {
            if arg.starts_with('-') || arg.is_empty() {
                continue;
            }
            let raw = arg.strip_prefix("file://").unwrap_or(arg);
            let decoded = percent_decode_path(raw);
            let p = PathBuf::from(decoded);
            consider(p, proc_bonus + 200, proc_snap.pid);
        }

        for fd_path in &proc_snap.open_fds {
            consider(fd_path.clone(), proc_bonus + 50, proc_snap.pid);
        }
    }

    best
}

pub fn percent_decode_path(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((h << 4) | l);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

pub fn path_to_file_uri(path: &Path) -> String {
    let raw = path.as_os_str().as_encoded_bytes();
    let mut out = String::from("file://");
    for &b in raw {
        let safe = b.is_ascii_alphanumeric()
            || matches!(b, b'/' | b'-' | b'_' | b'.' | b'~' | b':');
        if safe {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

pub fn build_uri_list(paths: &[PathBuf]) -> String {
    let mut out = String::new();
    for p in paths {
        out.push_str(&path_to_file_uri(p));
        out.push_str("\r\n");
    }
    out
}

pub fn build_gnome_copied_files(paths: &[PathBuf]) -> String {
    let mut out = String::from("copy");
    for p in paths {
        out.push('\n');
        out.push_str(&path_to_file_uri(p));
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TargetAction {
    TelegramDirect {
        use_flatpak: bool,
    },
    PortalCopyAndFocus {
        desktop_id: String,
        flatpak_app_id: Option<String>,
        app_label: String,
    },
    CopyFile,
    RevealInFiles,
    CopyPath,
    Email,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShareTarget {
    pub id: String,
    pub name: String,
    pub subtitle: String,
    pub icon_name: String,
    pub shortcut: Option<u8>,
    pub keywords: String,
    pub badge: Option<String>,
    pub action: TargetAction,
}

#[derive(Debug, Clone, Default)]
pub struct InstalledApps {
    pub flatpaks: HashSet<String>,
    pub native_desktops: HashSet<String>,
    pub has_xdg_email: bool,
    pub has_telegram_native: bool,
}

impl InstalledApps {
    fn has_app(&self, flatpak_id: &str, desktop_id: &str) -> (bool, Option<String>) {
        if self.flatpaks.contains(flatpak_id) {
            (true, Some(flatpak_id.to_string()))
        } else if self.native_desktops.contains(desktop_id) {
            (true, None)
        } else {
            (false, None)
        }
    }
}

pub fn build_targets(apps: &InstalledApps) -> Vec<ShareTarget> {
    let mut targets = Vec::new();

    if apps.flatpaks.contains("org.telegram.desktop") {
        targets.push(ShareTarget {
            id: "telegram".into(),
            name: "Telegram".into(),
            subtitle: "Send directly to a chat".into(),
            icon_name: "org.telegram.desktop".into(),
            shortcut: None,
            keywords: "telegram tg chat message direct".into(),
            badge: Some("Direct".into()),
            action: TargetAction::TelegramDirect { use_flatpak: true },
        });
    } else if apps.has_telegram_native || apps.native_desktops.contains("org.telegram.desktop.desktop")
    {
        targets.push(ShareTarget {
            id: "telegram".into(),
            name: "Telegram".into(),
            subtitle: "Send directly to a chat".into(),
            icon_name: "org.telegram.desktop".into(),
            shortcut: None,
            keywords: "telegram tg chat message direct".into(),
            badge: Some("Direct".into()),
            action: TargetAction::TelegramDirect { use_flatpak: false },
        });
    }

    let (has_slack, slack_fp) = apps.has_app("com.slack.Slack", "slack.desktop");
    if has_slack {
        let desktop_id = if slack_fp.is_some() {
            "com.slack.Slack.desktop"
        } else {
            "slack.desktop"
        };
        targets.push(ShareTarget {
            id: "slack".into(),
            name: "Slack".into(),
            subtitle: "Copy file & focus Slack (then Cmd+V)".into(),
            icon_name: "com.slack.Slack".into(),
            shortcut: None,
            keywords: "slack work chat channel dm".into(),
            badge: Some("Paste".into()),
            action: TargetAction::PortalCopyAndFocus {
                desktop_id: desktop_id.into(),
                flatpak_app_id: slack_fp,
                app_label: "Slack".into(),
            },
        });
    }

    let (has_karere, karere_fp) =
        apps.has_app("io.github.tobagin.karere", "io.github.tobagin.karere.desktop");
    if has_karere {
        targets.push(ShareTarget {
            id: "whatsapp".into(),
            name: "WhatsApp".into(),
            subtitle: "Copy file & focus Karere (then Cmd+V)".into(),
            icon_name: "io.github.tobagin.karere".into(),
            shortcut: None,
            keywords: "whatsapp wa karere chat message".into(),
            badge: Some("Paste".into()),
            action: TargetAction::PortalCopyAndFocus {
                desktop_id: "io.github.tobagin.karere.desktop".into(),
                flatpak_app_id: karere_fp,
                app_label: "WhatsApp".into(),
            },
        });
    }

    let (has_signal, signal_fp) = apps.has_app("org.signal.Signal", "signal-desktop.desktop");
    if has_signal {
        let desktop_id = if signal_fp.is_some() {
            "org.signal.Signal.desktop"
        } else {
            "signal-desktop.desktop"
        };
        targets.push(ShareTarget {
            id: "signal".into(),
            name: "Signal".into(),
            subtitle: "Copy file & focus Signal (then Cmd+V)".into(),
            icon_name: "org.signal.Signal".into(),
            shortcut: None,
            keywords: "signal chat message".into(),
            badge: Some("Paste".into()),
            action: TargetAction::PortalCopyAndFocus {
                desktop_id: desktop_id.into(),
                flatpak_app_id: signal_fp,
                app_label: "Signal".into(),
            },
        });
    }

    let (has_discord, discord_fp) = apps.has_app("com.discordapp.Discord", "discord.desktop");
    if has_discord {
        let desktop_id = if discord_fp.is_some() {
            "com.discordapp.Discord.desktop"
        } else {
            "discord.desktop"
        };
        targets.push(ShareTarget {
            id: "discord".into(),
            name: "Discord".into(),
            subtitle: "Copy file & focus Discord (then Cmd+V)".into(),
            icon_name: "com.discordapp.Discord".into(),
            shortcut: None,
            keywords: "discord chat".into(),
            badge: Some("Paste".into()),
            action: TargetAction::PortalCopyAndFocus {
                desktop_id: desktop_id.into(),
                flatpak_app_id: discord_fp,
                app_label: "Discord".into(),
            },
        });
    }

    targets.push(ShareTarget {
        id: "copy-file".into(),
        name: "Copy File".into(),
        subtitle: "Copy to clipboard (works in Flatpak apps)".into(),
        icon_name: "edit-copy-symbolic".into(),
        shortcut: None,
        keywords: "copy clipboard paste file".into(),
        badge: None,
        action: TargetAction::CopyFile,
    });

    targets.push(ShareTarget {
        id: "reveal-files".into(),
        name: "Show in Files".into(),
        subtitle: "Reveal file in Nautilus".into(),
        icon_name: "system-file-manager-symbolic".into(),
        shortcut: None,
        keywords: "files nautilus folder reveal show finder".into(),
        badge: None,
        action: TargetAction::RevealInFiles,
    });

    targets.push(ShareTarget {
        id: "copy-path".into(),
        name: "Copy Path".into(),
        subtitle: "Copy absolute file path as text".into(),
        icon_name: "insert-link-symbolic".into(),
        shortcut: None,
        keywords: "path text link location".into(),
        badge: None,
        action: TargetAction::CopyPath,
    });

    if apps.has_xdg_email {
        targets.push(ShareTarget {
            id: "email".into(),
            name: "Email".into(),
            subtitle: "Attach to a new email".into(),
            icon_name: "mail-send-symbolic".into(),
            shortcut: None,
            keywords: "mail email attach".into(),
            badge: None,
            action: TargetAction::Email,
        });
    }

    for (idx, t) in targets.iter_mut().enumerate() {
        if idx < 9 {
            t.shortcut = Some((idx + 1) as u8);
        }
    }

    targets
}

#[derive(Debug, Clone)]
pub struct ShareState {
    pub files: Vec<ShareFile>,
    pub targets: Vec<ShareTarget>,
    pub filter: String,
    pub selected_index: usize,
}

impl ShareState {
    pub fn new(files: Vec<ShareFile>, targets: Vec<ShareTarget>) -> Self {
        Self {
            files,
            targets,
            filter: String::new(),
            selected_index: 0,
        }
    }

    pub fn filtered_targets(&self) -> Vec<&ShareTarget> {
        let q = self.filter.trim().to_ascii_lowercase();
        if q.is_empty() {
            return self.targets.iter().collect();
        }
        self.targets
            .iter()
            .filter(|t| {
                t.name.to_ascii_lowercase().contains(&q)
                    || t.subtitle.to_ascii_lowercase().contains(&q)
                    || t.keywords.to_ascii_lowercase().contains(&q)
            })
            .collect()
    }

    pub fn set_filter(&mut self, query: String) {
        self.filter = query;
        let len = self.filtered_targets().len();
        if len == 0 {
            self.selected_index = 0;
        } else if self.selected_index >= len {
            self.selected_index = len - 1;
        }
    }

    pub fn select_next(&mut self) {
        let len = self.filtered_targets().len();
        if len > 0 {
            self.selected_index = (self.selected_index + 1) % len;
        }
    }

    pub fn select_prev(&mut self) {
        let len = self.filtered_targets().len();
        if len > 0 {
            self.selected_index = if self.selected_index == 0 {
                len - 1
            } else {
                self.selected_index - 1
            };
        }
    }

    pub fn selected_target(&self) -> Option<&ShareTarget> {
        let list = self.filtered_targets();
        list.get(self.selected_index).copied()
    }

    pub fn target_for_digit(&self, digit: u8) -> Option<&ShareTarget> {
        self.targets.iter().find(|t| t.shortcut == Some(digit))
    }

    pub fn header_title(&self) -> String {
        match self.files.len() {
            0 => "No file selected".into(),
            1 => self.files[0].file_name.clone(),
            n => format!("{} + {} more", self.files[0].file_name, n - 1),
        }
    }

    pub fn header_subtitle(&self) -> String {
        match self.files.len() {
            0 => "Drop a file here or pick one to share".into(),
            1 => format!("{}  |  {}", self.files[0].kind_label(), self.files[0].size_label()),
            n => {
                let total: u64 = self.files.iter().map(|f| f.size_bytes).sum();
                format!("{n} files  |  {}", format_size(total))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_exact_papers_pdf_by_title_without_pid() {
        let home = PathBuf::from("/home/user");
        let focus = FocusInfo {
            pid: None,
            wm_class: "org.gnome.Papers".into(),
            title: "Fling Pitch Deck".into(),
        };
        let procs = vec![
            ProcSnapshot {
                pid: 100,
                comm: "papers".into(),
                cmdline: vec![
                    "/usr/bin/papers".into(),
                    "/home/user/quarterly-report.pdf".into(),
                ],
                open_fds: vec![],
            },
            ProcSnapshot {
                pid: 200,
                comm: "papers".into(),
                cmdline: vec![
                    "/usr/bin/papers".into(),
                    "/home/user/fling-pitch-deck.pdf".into(),
                ],
                open_fds: vec![],
            },
        ];

        let detected = resolve_file_from_candidates(&focus, &procs, &home, |_| true).unwrap();
        assert_eq!(
            detected.path,
            PathBuf::from("/home/user/fling-pitch-deck.pdf")
        );
        assert_eq!(detected.source_pid, 200);
    }

    #[test]
    fn exact_pid_beats_other_processes() {
        let home = PathBuf::from("/home/user");
        let focus = FocusInfo {
            pid: Some(100),
            wm_class: "org.gnome.Papers".into(),
            title: "Untitled".into(),
        };
        let procs = vec![
            ProcSnapshot {
                pid: 100,
                comm: "papers".into(),
                cmdline: vec!["/usr/bin/papers".into(), "/home/user/first.pdf".into()],
                open_fds: vec![],
            },
            ProcSnapshot {
                pid: 300,
                comm: "papers".into(),
                cmdline: vec!["/usr/bin/papers".into(), "/home/user/newer.pdf".into()],
                open_fds: vec![],
            },
        ];

        let detected = resolve_file_from_candidates(&focus, &procs, &home, |_| true).unwrap();
        assert_eq!(detected.path, PathBuf::from("/home/user/first.pdf"));
    }

    #[test]
    fn falls_back_to_open_fd_and_ignores_cache_files() {
        let home = PathBuf::from("/home/user");
        let focus = FocusInfo {
            pid: Some(555),
            wm_class: "org.gnome.Loupe".into(),
            title: "diagram.png".into(),
        };
        let procs = vec![ProcSnapshot {
            pid: 555,
            comm: "loupe".into(),
            cmdline: vec!["/usr/bin/loupe".into()],
            open_fds: vec![
                PathBuf::from("/home/user/.cache/fontconfig/abc.cache"),
                PathBuf::from("/usr/share/icons/icon.png"),
                PathBuf::from("/home/user/Pictures/diagram.png"),
            ],
        }];

        let detected = resolve_file_from_candidates(&focus, &procs, &home, |_| true).unwrap();
        assert_eq!(detected.path, PathBuf::from("/home/user/Pictures/diagram.png"));
    }

    #[test]
    fn uri_encoding_handles_spaces_and_finnish_chars() {
        let p = PathBuf::from("/home/user/Esitys 2026 ääkköset #1.pdf");
        let uri = path_to_file_uri(&p);
        assert_eq!(
            uri,
            "file:///home/user/Esitys%202026%20%C3%A4%C3%A4kk%C3%B6set%20%231.pdf"
        );
        assert_eq!(
            percent_decode_path(uri.strip_prefix("file://").unwrap()),
            "/home/user/Esitys 2026 ääkköset #1.pdf"
        );
    }

    #[test]
    fn builds_targets_for_installed_flatpaks_with_shortcuts() {
        let mut apps = InstalledApps::default();
        apps.flatpaks.insert("org.telegram.desktop".into());
        apps.flatpaks.insert("com.slack.Slack".into());
        apps.flatpaks.insert("io.github.tobagin.karere".into());
        apps.has_xdg_email = true;

        let targets = build_targets(&apps);
        assert_eq!(targets[0].id, "telegram");
        assert_eq!(targets[0].shortcut, Some(1));
        assert_eq!(targets[1].id, "slack");
        assert_eq!(targets[1].shortcut, Some(2));
        assert_eq!(targets[2].id, "whatsapp");
        assert_eq!(targets[2].shortcut, Some(3));
        assert!(targets.iter().any(|t| t.id == "copy-file"));
        assert!(targets.iter().any(|t| t.id == "reveal-files"));
    }

    #[test]
    fn state_machine_filters_and_navigates() {
        let mut apps = InstalledApps::default();
        apps.flatpaks.insert("org.telegram.desktop".into());
        apps.flatpaks.insert("com.slack.Slack".into());
        apps.flatpaks.insert("io.github.tobagin.karere".into());

        let file = ShareFile::from_metadata(PathBuf::from("/home/user/deck.pdf"), 2_500_000, false);
        let mut state = ShareState::new(vec![file], build_targets(&apps));

        assert_eq!(state.selected_target().unwrap().id, "telegram");
        state.select_next();
        assert_eq!(state.selected_target().unwrap().id, "slack");
        state.select_prev();
        assert_eq!(state.selected_target().unwrap().id, "telegram");

        state.set_filter("whats".into());
        assert_eq!(state.filtered_targets().len(), 1);
        assert_eq!(state.selected_target().unwrap().id, "whatsapp");

        state.set_filter("nope".into());
        assert!(state.selected_target().is_none());
    }
}
