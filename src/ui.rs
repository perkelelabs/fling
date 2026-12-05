use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use gtk::gdk;
use gtk::gio;
use gtk::glib;
use gtk::graphene;
use gtk::gsk;

use crate::core::{
    build_targets, file_badge_class, InstalledApps, ShareFile, ShareState, ShareTarget,
};
use crate::dispatch::{dispatch_target, DispatchOutcome};
use crate::proc_detect::load_share_file;

const APP_CSS: &str = r#"
.fling-root {
    padding: 14px;
}

.fling-file-card {
    background-color: alpha(@window_fg_color, 0.055);
    border: 1px solid alpha(@window_fg_color, 0.11);
    border-radius: 12px;
    padding: 11px 13px;
}

.fling-file-card:hover {
    background-color: alpha(@window_fg_color, 0.085);
    border-color: alpha(@window_fg_color, 0.18);
}

.fling-file-icon-box {
    min-width: 40px;
    min-height: 40px;
    border-radius: 10px;
}

.fling-file-icon-pdf {
    background-color: alpha(#e01b24, 0.20);
    color: #ff7b63;
}

.fling-file-icon-media {
    background-color: alpha(#3584e4, 0.20);
    color: #78aeed;
}

.fling-file-icon-folder {
    background-color: alpha(#f6d32d, 0.20);
    color: #f8e45c;
}

.fling-file-icon-default {
    background-color: alpha(@window_fg_color, 0.10);
    color: @window_fg_color;
}

.fling-action-icon-box {
    min-width: 28px;
    min-height: 28px;
    border-radius: 8px;
    background-color: alpha(@window_fg_color, 0.09);
}

.fling-file-name {
    font-size: 14px;
    font-weight: 700;
}

.fling-file-meta {
    font-size: 12px;
    opacity: 0.68;
}

.fling-drag-pill {
    background-color: alpha(@window_fg_color, 0.07);
    border: 1px solid alpha(@window_fg_color, 0.09);
    border-radius: 999px;
    padding: 3px 9px;
    font-size: 11px;
    font-weight: 600;
    opacity: 0.8;
}

.fling-search {
    border-radius: 10px;
    min-height: 36px;
}

.fling-list {
    background: transparent;
}

.fling-list row {
    border-radius: 10px;
    padding: 2px 4px;
    margin-bottom: 2px;
}

.fling-list row:selected {
    background-color: alpha(@accent_bg_color, 0.22);
}

.fling-row-box {
    padding: 7px 8px;
}

.fling-target-title {
    font-size: 13.5px;
    font-weight: 650;
}

.fling-target-sub {
    font-size: 11.5px;
    opacity: 0.65;
}

.fling-badge-direct {
    background-color: alpha(@accent_bg_color, 0.22);
    color: @accent_color;
    border-radius: 999px;
    padding: 2px 8px;
    font-size: 10.5px;
    font-weight: 700;
}

.fling-badge-paste {
    background-color: alpha(@window_fg_color, 0.08);
    border-radius: 999px;
    padding: 2px 8px;
    font-size: 10.5px;
    font-weight: 600;
    opacity: 0.78;
}

.fling-keycap {
    background-color: alpha(@window_fg_color, 0.08);
    border: 1px solid alpha(@window_fg_color, 0.13);
    border-radius: 6px;
    padding: 1px 7px;
    font-size: 11px;
    font-weight: 700;
    font-family: monospace;
    opacity: 0.78;
    min-width: 14px;
}

.fling-footer {
    font-size: 11px;
    opacity: 0.56;
    padding-top: 2px;
}

.fling-status-error {
    color: @error_color;
    font-size: 12px;
    font-weight: 600;
}
"#;

pub struct ShareWindowController {
    pub window: adw::ApplicationWindow,
    app: adw::Application,
    state: Rc<RefCell<ShareState>>,
    apps: Rc<InstalledApps>,
    hold_guard: Rc<RefCell<Option<gio::ApplicationHoldGuard>>>,
    clipboard_watcher_connected: Rc<RefCell<bool>>,

    file_icon: gtk::Image,
    file_icon_box: gtk::Box,
    file_title: gtk::Label,
    file_meta: gtk::Label,
    drag_pill: gtk::Box,
    pick_btn: gtk::Button,
    search_entry: gtk::SearchEntry,
    list_box: gtk::ListBox,
    error_label: gtk::Label,
}

impl ShareWindowController {
    pub fn new(app: &adw::Application, apps: InstalledApps) -> Rc<Self> {
        install_css();

        let window = adw::ApplicationWindow::builder()
            .application(app)
            .title("Fling")
            .default_width(430)
            .resizable(false)
            .build();

        let targets = build_targets(&apps);
        let state = Rc::new(RefCell::new(ShareState::new(Vec::new(), targets)));
        let apps = Rc::new(apps);
        let hold_guard: Rc<RefCell<Option<gio::ApplicationHoldGuard>>> =
            Rc::new(RefCell::new(None));
        let clipboard_watcher_connected = Rc::new(RefCell::new(false));

        let root = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(10)
            .css_classes(["fling-root"])
            .build();

        // Compact header bar (drag window + close button)
        let header = adw::HeaderBar::builder()
            .show_start_title_buttons(false)
            .show_end_title_buttons(true)
            .centering_policy(adw::CenteringPolicy::Strict)
            .build();
        let title_widget = adw::WindowTitle::new("Share", "");
        header.set_title_widget(Some(&title_widget));

        let pick_btn = gtk::Button::builder()
            .icon_name("document-open-symbolic")
            .tooltip_text("Choose another file")
            .css_classes(["flat"])
            .build();
        header.pack_start(&pick_btn);

        let outer = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .build();
        outer.append(&header);
        outer.append(&root);
        window.set_content(Some(&outer));

        // Top File Card (acts as DragSource)
        let file_card = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .spacing(12)
            .valign(gtk::Align::Center)
            .css_classes(["fling-file-card"])
            .build();

        let file_icon_box = gtk::Box::builder()
            .width_request(40)
            .height_request(40)
            .halign(gtk::Align::Start)
            .valign(gtk::Align::Center)
            .css_classes(["fling-file-icon-box", "fling-file-icon-default"])
            .build();
        let file_icon = gtk::Image::builder()
            .icon_name("text-x-generic-symbolic")
            .pixel_size(20)
            .width_request(40)
            .height_request(40)
            .halign(gtk::Align::Center)
            .valign(gtk::Align::Center)
            .build();
        file_icon_box.append(&file_icon);

        let file_text_box = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(2)
            .hexpand(true)
            .valign(gtk::Align::Center)
            .build();

        let file_title = gtk::Label::builder()
            .label("No file selected")
            .xalign(0.0)
            .ellipsize(gtk::pango::EllipsizeMode::Middle)
            .css_classes(["fling-file-name"])
            .build();

        let file_meta = gtk::Label::builder()
            .label("Drop a file here or click Open")
            .xalign(0.0)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .css_classes(["fling-file-meta"])
            .build();

        file_text_box.append(&file_title);
        file_text_box.append(&file_meta);

        let drag_pill = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .spacing(4)
            .valign(gtk::Align::Center)
            .css_classes(["fling-drag-pill"])
            .tooltip_text("Drag this card into any app or browser window")
            .build();
        let drag_icon = gtk::Image::builder()
            .icon_name("list-drag-handle-symbolic")
            .pixel_size(12)
            .build();
        let drag_lbl = gtk::Label::new(Some("Drag"));
        drag_pill.append(&drag_icon);
        drag_pill.append(&drag_lbl);

        file_card.append(&file_icon_box);
        file_card.append(&file_text_box);
        file_card.append(&drag_pill);
        root.append(&file_card);

        // Filter SearchEntry
        let search_entry = gtk::SearchEntry::builder()
            .placeholder_text("Filter targets or press 1-9...")
            .css_classes(["fling-search"])
            .build();
        root.append(&search_entry);

        // Error label (hidden by default)
        let error_label = gtk::Label::builder()
            .xalign(0.0)
            .wrap(true)
            .visible(false)
            .css_classes(["fling-status-error"])
            .build();
        root.append(&error_label);

        // Target ListBox
        let list_box = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::Single)
            .activate_on_single_click(true)
            .css_classes(["fling-list"])
            .build();
        root.append(&list_box);

        // Footer hint
        let footer = gtk::Label::builder()
            .label("Enter Share  |  1-9 Quick  |  Drag card to drop  |  Esc Close")
            .xalign(0.5)
            .css_classes(["fling-footer"])
            .build();
        root.append(&footer);

        let controller = Rc::new(Self {
            window: window.clone(),
            app: app.clone(),
            state,
            apps,
            hold_guard,
            clipboard_watcher_connected,
            file_icon,
            file_icon_box,
            file_title,
            file_meta,
            drag_pill,
            pick_btn,
            search_entry,
            list_box,
            error_label,
        });

        controller.setup_drag_source(&file_card);
        controller.setup_drop_target(&window);
        controller.setup_signals();
        controller.rebuild_rows();

        controller
    }

    pub fn set_files(self: &Rc<Self>, files: Vec<ShareFile>) {
        {
            let mut st = self.state.borrow_mut();
            st.files = files;
            st.filter.clear();
            st.selected_index = 0;
        }
        self.error_label.set_visible(false);
        self.search_entry.set_text("");
        self.refresh_file_card();
        self.rebuild_rows();
    }

    pub fn show_sheet(self: &Rc<Self>) {
        // Release any old clipboard hold guard when reopening the window.
        self.hold_guard.borrow_mut().take();
        self.window.set_visible(true);
        self.window.present();
        self.search_entry.grab_focus();
    }

    pub fn capture_screenshot_and_quit(self: &Rc<Self>, out_path: PathBuf) {
        let win = self.window.clone();
        let app = self.app.clone();
        glib::timeout_add_local_once(Duration::from_millis(350), move || {
            let paintable = gtk::WidgetPaintable::new(Some(&win));
            let width = win.width().max(1) as f32;
            let height = win.height().max(1) as f32;
            let snapshot = gtk::Snapshot::new();
            paintable.snapshot(&snapshot, width as f64, height as f64);
            if let Some(node) = snapshot.to_node() {
                let rect = graphene::Rect::new(0.0, 0.0, width, height);
                if let Some(renderer) = win.renderer() {
                    let texture = renderer.render_texture(node, Some(&rect));
                    if let Err(e) = texture.save_to_png(&out_path) {
                        eprintln!("Failed to save screenshot: {e}");
                    } else {
                        println!("Saved screenshot to {}", out_path.display());
                    }
                } else {
                    let renderer = gsk::CairoRenderer::new();
                    if renderer
                        .realize_for_display(&gtk::prelude::WidgetExt::display(&win))
                        .is_ok()
                    {
                        let texture = renderer.render_texture(node, Some(&rect));
                        let _ = texture.save_to_png(&out_path);
                        renderer.unrealize();
                    }
                }
            }
            app.quit();
        });
    }

    fn refresh_file_card(&self) {
        let st = self.state.borrow();
        self.file_title.set_label(&st.header_title());
        self.file_meta.set_label(&st.header_subtitle());
        for cls in [
            "fling-file-icon-pdf",
            "fling-file-icon-media",
            "fling-file-icon-folder",
            "fling-file-icon-default",
        ] {
            self.file_icon_box.remove_css_class(cls);
        }
        if let Some(first) = st.files.first() {
            self.file_icon.set_icon_name(Some(first.icon_name()));
            self.file_icon_box
                .add_css_class(file_badge_class(&first.file_name, first.is_dir));
            self.drag_pill.set_visible(true);
        } else {
            self.file_icon.set_icon_name(Some("document-open-symbolic"));
            self.file_icon_box.add_css_class("fling-file-icon-default");
            self.drag_pill.set_visible(false);
        }
    }

    fn rebuild_rows(self: &Rc<Self>) {
        while let Some(child) = self.list_box.first_child() {
            self.list_box.remove(&child);
        }

        let st = self.state.borrow();
        let filtered = st.filtered_targets();
        let selected_idx = st.selected_index;
        let has_files = !st.files.is_empty();

        for (idx, target) in filtered.iter().enumerate() {
            let row = build_target_row(target);
            row.set_sensitive(has_files);
            self.list_box.append(&row);
            if idx == selected_idx {
                self.list_box.select_row(Some(&row));
            }
        }
    }

    fn sync_selection(&self) {
        let idx = self.state.borrow().selected_index as i32;
        if let Some(row) = self.list_box.row_at_index(idx) {
            self.list_box.select_row(Some(&row));
        }
    }

    fn setup_drag_source(self: &Rc<Self>, card: &gtk::Box) {
        let drag_source = gtk::DragSource::new();
        drag_source.set_actions(gdk::DragAction::COPY);

        let state_ref = self.state.clone();
        drag_source.connect_prepare(move |_src, _x, _y| {
            let st = state_ref.borrow();
            if st.files.is_empty() {
                return None;
            }
            let gfiles: Vec<gio::File> = st
                .files
                .iter()
                .map(|f| gio::File::for_path(&f.path))
                .collect();
            let list = gdk::FileList::from_array(&gfiles);
            Some(gdk::ContentProvider::for_value(&list.to_value()))
        });

        let card_clone = card.clone();
        drag_source.connect_drag_begin(move |src, _drag| {
            let paintable = gtk::WidgetPaintable::new(Some(&card_clone));
            src.set_icon(Some(&paintable), 24, 24);
        });

        let this = Rc::downgrade(self);
        drag_source.connect_drag_end(move |_src, _drag, _delete_data| {
            if let Some(ctrl) = this.upgrade() {
                // Close after a drag finishes cleanly.
                ctrl.window.set_visible(false);
                if ctrl.hold_guard.borrow().is_none() {
                    let app = ctrl.app.clone();
                    glib::timeout_add_local_once(Duration::from_millis(250), move || {
                        app.quit();
                    });
                }
            }
        });

        card.add_controller(drag_source);
    }

    fn setup_drop_target(self: &Rc<Self>, window: &adw::ApplicationWindow) {
        let drop_target = gtk::DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY);
        let this = Rc::downgrade(self);
        drop_target.connect_drop(move |_target, value, _x, _y| {
            let Some(ctrl) = this.upgrade() else {
                return false;
            };
            let Ok(list) = value.get::<gdk::FileList>() else {
                return false;
            };
            let mut loaded = Vec::new();
            for gf in list.files() {
                if let Some(p) = gf.path() {
                    if let Ok(sf) = load_share_file(&p) {
                        loaded.push(sf);
                    }
                }
            }
            if !loaded.is_empty() {
                ctrl.set_files(loaded);
                return true;
            }
            false
        });
        window.add_controller(drop_target);
    }

    fn setup_signals(self: &Rc<Self>) {
        // Open FileDialog button
        let this = Rc::downgrade(self);
        self.pick_btn.connect_clicked(move |_| {
            let Some(ctrl) = this.upgrade() else { return };
            ctrl.open_file_picker();
        });

        // Search filter updates
        let this = Rc::downgrade(self);
        self.search_entry.connect_search_changed(move |entry| {
            let Some(ctrl) = this.upgrade() else { return };
            ctrl.state
                .borrow_mut()
                .set_filter(entry.text().to_string());
            ctrl.rebuild_rows();
        });

        // Search entry Enter triggers selected target
        let this = Rc::downgrade(self);
        self.search_entry.connect_activate(move |_| {
            let Some(ctrl) = this.upgrade() else { return };
            ctrl.trigger_selected();
        });

        // Clicking a row activates that target
        let this = Rc::downgrade(self);
        self.list_box.connect_row_activated(move |_lb, row| {
            let Some(ctrl) = this.upgrade() else { return };
            let idx = row.index();
            if idx >= 0 {
                ctrl.state.borrow_mut().selected_index = idx as usize;
                ctrl.trigger_selected();
            }
        });

        // Window-level keyboard handling (Capture phase so arrows/Esc/1-9 work smoothly)
        let key_ctrl = gtk::EventControllerKey::new();
        key_ctrl.set_propagation_phase(gtk::PropagationPhase::Capture);
        let this = Rc::downgrade(self);
        key_ctrl.connect_key_pressed(move |_kc, key, _code, mods| {
            let Some(ctrl) = this.upgrade() else {
                return glib::Propagation::Proceed;
            };

            match key {
                gdk::Key::Escape => {
                    ctrl.dismiss_window();
                    return glib::Propagation::Stop;
                }
                gdk::Key::Down => {
                    ctrl.state.borrow_mut().select_next();
                    ctrl.sync_selection();
                    return glib::Propagation::Stop;
                }
                gdk::Key::Up => {
                    ctrl.state.borrow_mut().select_prev();
                    ctrl.sync_selection();
                    return glib::Propagation::Stop;
                }
                gdk::Key::n if mods.contains(gdk::ModifierType::CONTROL_MASK) => {
                    ctrl.state.borrow_mut().select_next();
                    ctrl.sync_selection();
                    return glib::Propagation::Stop;
                }
                gdk::Key::p if mods.contains(gdk::ModifierType::CONTROL_MASK) => {
                    ctrl.state.borrow_mut().select_prev();
                    ctrl.sync_selection();
                    return glib::Propagation::Stop;
                }
                gdk::Key::Return | gdk::Key::KP_Enter => {
                    ctrl.trigger_selected();
                    return glib::Propagation::Stop;
                }
                _ => {}
            }

            // Quick 1-9 launch when filter box is empty (or with Alt+1-9 anytime)
            let digit = match key {
                gdk::Key::_1 | gdk::Key::KP_1 => Some(1),
                gdk::Key::_2 | gdk::Key::KP_2 => Some(2),
                gdk::Key::_3 | gdk::Key::KP_3 => Some(3),
                gdk::Key::_4 | gdk::Key::KP_4 => Some(4),
                gdk::Key::_5 | gdk::Key::KP_5 => Some(5),
                gdk::Key::_6 | gdk::Key::KP_6 => Some(6),
                gdk::Key::_7 | gdk::Key::KP_7 => Some(7),
                gdk::Key::_8 | gdk::Key::KP_8 => Some(8),
                gdk::Key::_9 | gdk::Key::KP_9 => Some(9),
                _ => None,
            };
            if let Some(d) = digit {
                let filter_empty = ctrl.state.borrow().filter.is_empty();
                let alt_held = mods.contains(gdk::ModifierType::ALT_MASK);
                if filter_empty || alt_held {
                    let target = ctrl.state.borrow().target_for_digit(d).cloned();
                    if let Some(t) = target {
                        ctrl.execute_target(&t);
                        return glib::Propagation::Stop;
                    }
                }
            }

            glib::Propagation::Proceed
        });
        self.window.add_controller(key_ctrl);

        // Close request: hide if holding clipboard, otherwise quit cleanly.
        let hold_ref = self.hold_guard.clone();
        let app_ref = self.app.clone();
        self.window.connect_close_request(move |win| {
            if hold_ref.borrow().is_some() {
                win.set_visible(false);
                glib::Propagation::Stop
            } else {
                app_ref.quit();
                glib::Propagation::Proceed
            }
        });
    }

    fn open_file_picker(self: &Rc<Self>) {
        let dialog = gtk::FileDialog::builder().title("Choose File to Share").build();
        let this = Rc::downgrade(self);
        dialog.open_multiple(Some(&self.window), gio::Cancellable::NONE, move |res| {
            let Some(ctrl) = this.upgrade() else { return };
            let Ok(list_model) = res else { return };
            let mut files = Vec::new();
            for i in 0..list_model.n_items() {
                if let Some(obj) = list_model.item(i) {
                    if let Ok(gf) = obj.downcast::<gio::File>() {
                        if let Some(p) = gf.path() {
                            if let Ok(sf) = load_share_file(&p) {
                                files.push(sf);
                            }
                        }
                    }
                }
            }
            if !files.is_empty() {
                ctrl.set_files(files);
            }
        });
    }

    fn trigger_selected(self: &Rc<Self>) {
        let target = self.state.borrow().selected_target().cloned();
        if let Some(t) = target {
            self.execute_target(&t);
        }
    }

    fn execute_target(self: &Rc<Self>, target: &ShareTarget) {
        let files = self.state.borrow().files.clone();
        if files.is_empty() {
            self.open_file_picker();
            return;
        }

        let clipboard = gtk::prelude::WidgetExt::display(&self.window).clipboard();
        match dispatch_target(target, &files, &self.apps, &clipboard) {
            Ok(DispatchOutcome::Done { message }) => {
                self.send_notification("Fling", &message);
                self.window.set_visible(false);
                // Give short async focus timers (e.g. Telegram focus) time to run.
                let hold_ref = self.hold_guard.clone();
                let app = self.app.clone();
                glib::timeout_add_local_once(Duration::from_millis(450), move || {
                    if hold_ref.borrow().is_none() {
                        app.quit();
                    }
                });
            }
            Ok(DispatchOutcome::KeepClipboardAlive { message }) => {
                self.send_notification("Fling", &message);
                // Hold the application alive in background while we own the Wayland clipboard.
                *self.hold_guard.borrow_mut() = Some(self.app.hold());
                self.ensure_clipboard_watcher(&clipboard);
                self.window.set_visible(false);
            }
            Err(err) => {
                self.error_label.set_label(&err);
                self.error_label.set_visible(true);
            }
        }
    }

    fn ensure_clipboard_watcher(self: &Rc<Self>, clipboard: &gdk::Clipboard) {
        if *self.clipboard_watcher_connected.borrow() {
            return;
        }
        *self.clipboard_watcher_connected.borrow_mut() = true;

        let hold_ref = self.hold_guard.clone();
        let win_ref = self.window.clone();
        let app_ref = self.app.clone();
        clipboard.connect_changed(move |cb| {
            if !cb.is_local() && !win_ref.is_visible() {
                hold_ref.borrow_mut().take();
                app_ref.quit();
            }
        });
    }

    fn dismiss_window(&self) {
        if self.hold_guard.borrow().is_some() {
            self.window.set_visible(false);
        } else {
            self.app.quit();
        }
    }

    fn send_notification(&self, title: &str, body: &str) {
        let notif = gio::Notification::new(title);
        notif.set_body(Some(body));
        self.app.send_notification(Some("fling-status"), &notif);
    }
}

fn build_target_row(target: &ShareTarget) -> gtk::ListBoxRow {
    let hbox = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(12)
        .valign(gtk::Align::Center)
        .css_classes(["fling-row-box"])
        .build();

    if target.icon_name.ends_with("-symbolic") {
        let icon_box = gtk::Box::builder()
            .width_request(28)
            .height_request(28)
            .halign(gtk::Align::Start)
            .valign(gtk::Align::Center)
            .css_classes(["fling-action-icon-box"])
            .build();
        let icon = gtk::Image::builder()
            .icon_name(&target.icon_name)
            .pixel_size(15)
            .width_request(28)
            .height_request(28)
            .halign(gtk::Align::Center)
            .valign(gtk::Align::Center)
            .build();
        icon_box.append(&icon);
        hbox.append(&icon_box);
    } else {
        let icon = gtk::Image::builder()
            .icon_name(&target.icon_name)
            .pixel_size(28)
            .build();
        hbox.append(&icon);
    }

    let text_box = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(1)
        .hexpand(true)
        .valign(gtk::Align::Center)
        .build();

    let title = gtk::Label::builder()
        .label(&target.name)
        .xalign(0.0)
        .css_classes(["fling-target-title"])
        .build();

    let sub = gtk::Label::builder()
        .label(&target.subtitle)
        .xalign(0.0)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .css_classes(["fling-target-sub"])
        .build();

    text_box.append(&title);
    text_box.append(&sub);

    hbox.append(&text_box);

    if let Some(badge_text) = &target.badge {
        let css = if badge_text == "Direct" {
            "fling-badge-direct"
        } else {
            "fling-badge-paste"
        };
        let badge = gtk::Label::builder()
            .label(badge_text)
            .valign(gtk::Align::Center)
            .css_classes([css])
            .build();
        hbox.append(&badge);
    }

    if let Some(digit) = target.shortcut {
        let keycap = gtk::Label::builder()
            .label(digit.to_string())
            .valign(gtk::Align::Center)
            .css_classes(["fling-keycap"])
            .build();
        hbox.append(&keycap);
    }

    let row = gtk::ListBoxRow::new();
    row.set_child(Some(&hbox));
    row
}

fn install_css() {
    let provider = gtk::CssProvider::new();
    provider.load_from_string(APP_CSS);
    if let Some(display) = gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}
