use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::gio;
use gtk4::glib;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;

use crate::models::process::{ProcessInfo, ProcessSignal, ProcessSortBy};
use crate::models::system::SystemSnapshot;
use crate::system::format::format_bytes;
use crate::system::process::send_process_signal;
use crate::ui::widgets::metric_card::{card_box, eyebrow_label};

// ---- GObject row model for virtualized `gtk4::ColumnView` ----
mod imp {
    use std::cell::RefCell;
    use gtk4::glib;
    use gtk4::subclass::prelude::*;

    use crate::models::process::ProcessInfo;

    #[derive(Default)]
    pub struct ProcessRowObject {
        pub info: RefCell<Option<ProcessInfo>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for ProcessRowObject {
        const NAME: &'static str = "SysScopeProcessRowObject";
        type Type = super::ProcessRowObject;
    }

    impl ObjectImpl for ProcessRowObject {}
}

glib::wrapper! {
    pub struct ProcessRowObject(ObjectSubclass<imp::ProcessRowObject>);
}

impl ProcessRowObject {
    pub fn new(info: ProcessInfo) -> Self {
        let obj: Self = glib::Object::new();
        *gtk4::subclass::prelude::ObjectSubclassIsExt::imp(&obj)
            .info
            .borrow_mut() = Some(info);
        obj
    }

    pub fn info(&self) -> Option<ProcessInfo> {
        gtk4::subclass::prelude::ObjectSubclassIsExt::imp(self)
            .info
            .borrow()
            .clone()
    }
}

struct SharedProcessState {
    latest: Vec<ProcessInfo>,
    filter: String,
    sort_by: ProcessSortBy,
    descending: bool,
    selected_pid: Option<i32>,
}

/// Interactive Process Manager using native virtualized `gtk4::ColumnView`, search, sorting,
/// live detail inspector, and confirmation-guarded signal controls.
#[derive(Clone)]
pub struct ProcessesPage {
    root: gtk4::Box,
    store: gio::ListStore,
    selection: gtk4::SingleSelection,
    state: Rc<RefCell<SharedProcessState>>,
    count_pill: gtk4::Label,
    syncing_selection: Rc<Cell<bool>>,

    // Inspector widgets
    detail_title: gtk4::Label,
    detail_meta: gtk4::Label,
    detail_cmd: gtk4::Label,
    detail_io: gtk4::Label,
    btn_term: gtk4::Button,
    btn_kill: gtk4::Button,
    btn_stop: gtk4::Button,
    btn_cont: gtk4::Button,
}

impl ProcessesPage {
    pub fn new(
        parent_window: &adw::ApplicationWindow,
        toast_overlay: &adw::ToastOverlay,
        on_force_refresh: Rc<dyn Fn()>,
    ) -> Self {
        let root = gtk4::Box::new(gtk4::Orientation::Vertical, 10);
        root.set_margin_top(12);
        root.set_margin_bottom(14);
        root.set_margin_start(16);
        root.set_margin_end(16);
        root.set_vexpand(true);
        root.set_hexpand(true);

        let state = Rc::new(RefCell::new(SharedProcessState {
            latest: Vec::new(),
            filter: String::new(),
            sort_by: ProcessSortBy::Cpu,
            descending: true,
            selected_pid: None,
        }));

        // ---- Top Controls Bar ----
        let toolbar = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);

        let search_entry = gtk4::SearchEntry::builder()
            .placeholder_text("Filter by name, PID, user, or command…")
            .hexpand(true)
            .build();

        let sort_options = gtk4::StringList::new(&["Sort: CPU %", "Sort: Memory", "Sort: PID", "Sort: Name"]);
        let sort_dropdown = gtk4::DropDown::new(Some(sort_options), gtk4::Expression::NONE);
        sort_dropdown.set_selected(0);

        let dir_btn = gtk4::Button::builder()
            .icon_name("view-sort-descending-symbolic")
            .tooltip_text("Toggle sort order (Descending / Ascending)")
            .build();
        dir_btn.add_css_class("flat");

        let count_pill = gtk4::Label::new(Some("0 processes"));
        count_pill.add_css_class("sysscope-pill");
        count_pill.add_css_class("sysscope-mono-sm");

        toolbar.append(&search_entry);
        toolbar.append(&sort_dropdown);
        toolbar.append(&dir_btn);
        toolbar.append(&count_pill);
        root.append(&toolbar);

        // ---- Virtualized `ColumnView` Table ----
        let store = gio::ListStore::new::<ProcessRowObject>();
        let selection = gtk4::SingleSelection::new(Some(store.clone()));
        selection.set_autoselect(false);
        selection.set_can_unselect(true);

        let column_view = gtk4::ColumnView::new(Some(selection.clone()));
        column_view.add_css_class("sysscope-table");
        column_view.set_show_row_separators(true);
        column_view.set_single_click_activate(false);

        column_view.append_column(&make_text_column("PID", 78, false, 1.0, |p| {
            p.pid.to_string()
        }));
        column_view.append_column(&make_name_column());
        column_view.append_column(&make_text_column("USER", 105, false, 0.0, |p| {
            p.user.clone()
        }));
        column_view.append_column(&make_text_column("STATE", 92, false, 0.0, |p| {
            p.state.label().to_string()
        }));
        column_view.append_column(&make_text_column("CPU %", 86, false, 1.0, |p| {
            format!("{:.1}%", p.cpu_percent)
        }));
        column_view.append_column(&make_text_column("MEMORY", 136, false, 1.0, |p| {
            format!("{} ({:.1}%)", format_bytes(p.memory_bytes), p.memory_percent)
        }));

        let table_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Automatic)
            .vscrollbar_policy(gtk4::PolicyType::Automatic)
            .vexpand(true)
            .hexpand(true)
            .child(&column_view)
            .build();

        let table_frame = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        table_frame.add_css_class("sysscope-card");
        table_frame.set_vexpand(true);
        table_frame.append(&table_scroll);
        root.append(&table_frame);

        // ---- Bottom Process Details & Actions Card ----
        let detail_card = card_box(8);

        let detail_top = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        let detail_hdr_col = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
        detail_hdr_col.set_hexpand(true);
        detail_hdr_col.append(&eyebrow_label("Selected Process"));

        let detail_title = gtk4::Label::new(Some("Select a process to inspect details"));
        detail_title.set_xalign(0.0);
        detail_title.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        detail_title.add_css_class("sysscope-section-title");
        detail_hdr_col.append(&detail_title);

        let actions_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        actions_box.set_valign(gtk4::Align::Center);

        let btn_stop = gtk4::Button::with_label("Suspend");
        let btn_cont = gtk4::Button::with_label("Resume");
        let btn_term = gtk4::Button::with_label("Terminate");
        let btn_kill = gtk4::Button::with_label("Force Kill");
        btn_kill.add_css_class("destructive-action");

        for b in [&btn_stop, &btn_cont, &btn_term, &btn_kill] {
            b.set_sensitive(false);
            actions_box.append(b);
        }

        detail_top.append(&detail_hdr_col);
        detail_top.append(&actions_box);
        detail_card.append(&detail_top);

        let detail_meta = gtk4::Label::new(Some("PID —  ·  PPID —  ·  User —  ·  Threads —  ·  Nice —"));
        detail_meta.set_xalign(0.0);
        detail_meta.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        detail_meta.add_css_class("sysscope-mono-sm");
        detail_meta.add_css_class("sysscope-muted");

        let detail_io = gtk4::Label::new(Some("Virtual Memory —  ·  Disk I/O —"));
        detail_io.set_xalign(0.0);
        detail_io.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        detail_io.add_css_class("sysscope-mono-sm");
        detail_io.add_css_class("sysscope-muted");

        let detail_cmd = gtk4::Label::new(Some("Command: —"));
        detail_cmd.set_xalign(0.0);
        detail_cmd.set_selectable(true);
        detail_cmd.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        detail_cmd.add_css_class("sysscope-mono-sm");

        detail_card.append(&detail_meta);
        detail_card.append(&detail_io);
        detail_card.append(&detail_cmd);
        root.append(&detail_card);

        let page = Self {
            root,
            store,
            selection,
            state,
            count_pill,
            syncing_selection: Rc::new(Cell::new(false)),
            detail_title,
            detail_meta,
            detail_cmd,
            detail_io,
            btn_term: btn_term.clone(),
            btn_kill: btn_kill.clone(),
            btn_stop: btn_stop.clone(),
            btn_cont: btn_cont.clone(),
        };

        // Wire search filter
        {
            let p = page.clone();
            search_entry.connect_search_changed(move |entry| {
                p.state.borrow_mut().filter = entry.text().to_string();
                p.rebuild_rows();
            });
        }

        // Wire sort dropdown
        {
            let p = page.clone();
            sort_dropdown.connect_selected_notify(move |dd| {
                let sort_by = match dd.selected() {
                    0 => ProcessSortBy::Cpu,
                    1 => ProcessSortBy::Memory,
                    2 => ProcessSortBy::Pid,
                    _ => ProcessSortBy::Name,
                };
                p.state.borrow_mut().sort_by = sort_by;
                p.rebuild_rows();
            });
        }

        // Wire sort direction button
        {
            let p = page.clone();
            dir_btn.connect_clicked(move |btn| {
                let desc = {
                    let mut st = p.state.borrow_mut();
                    st.descending = !st.descending;
                    st.descending
                };
                btn.set_icon_name(if desc {
                    "view-sort-descending-symbolic"
                } else {
                    "view-sort-ascending-symbolic"
                });
                p.rebuild_rows();
            });
        }

        // Wire row selection -> inspector
        {
            let p = page.clone();
            page.selection.connect_selected_item_notify(move |sel| {
                if p.syncing_selection.get() {
                    return;
                }
                let info = sel
                    .selected_item()
                    .and_then(|o| o.downcast::<ProcessRowObject>().ok())
                    .and_then(|row| row.info());
                p.state.borrow_mut().selected_pid = info.as_ref().map(|i| i.pid);
                p.update_inspector(info.as_ref());
            });
        }

        // Wire safe signal actions with confirmation dialogs
        let bind_signal = |btn: &gtk4::Button, signal: ProcessSignal| {
            let p = page.clone();
            let win = parent_window.clone();
            let toast = toast_overlay.clone();
            let refresh = on_force_refresh.clone();
            btn.connect_clicked(move |_| {
                let selected = {
                    let st = p.state.borrow();
                    st.selected_pid
                        .and_then(|pid| st.latest.iter().find(|proc| proc.pid == pid).cloned())
                };
                if let Some(proc_info) = selected {
                    confirm_and_send_signal(&win, &toast, &proc_info, signal, refresh.clone());
                }
            });
        };

        bind_signal(&btn_term, ProcessSignal::Terminate);
        bind_signal(&btn_kill, ProcessSignal::Kill);
        bind_signal(&btn_stop, ProcessSignal::Stop);
        bind_signal(&btn_cont, ProcessSignal::Continue);

        page
    }

    pub fn widget(&self) -> &gtk4::Box {
        &self.root
    }

    pub fn update(&self, snap: &SystemSnapshot) {
        self.state.borrow_mut().latest = snap.processes.clone();
        // Skip expensive GTK ListStore diffing while another navigation page is active.
        if self.root.is_mapped() {
            self.rebuild_rows();
        }
    }

    /// Force an immediate table rebuild when the user navigates to the Processes page.
    pub fn on_activated(&self) {
        self.rebuild_rows();
    }

    fn rebuild_rows(&self) {
        let (filtered, selected_pid, total_count) = {
            let st = self.state.borrow();
            let total = st.latest.len();
            let q = st.filter.trim().to_ascii_lowercase();

            let mut list: Vec<ProcessInfo> = if q.is_empty() {
                st.latest.clone()
            } else {
                st.latest
                    .iter()
                    .filter(|p| {
                        p.name.to_ascii_lowercase().contains(&q)
                            || p.user.to_ascii_lowercase().contains(&q)
                            || p.cmdline.to_ascii_lowercase().contains(&q)
                            || p.pid.to_string().contains(&q)
                    })
                    .cloned()
                    .collect()
            };

            list.sort_by(|a, b| {
                let ord = match st.sort_by {
                    ProcessSortBy::Cpu => a
                        .cpu_percent
                        .total_cmp(&b.cpu_percent)
                        .then_with(|| a.memory_bytes.cmp(&b.memory_bytes)),
                    ProcessSortBy::Memory => a
                        .memory_bytes
                        .cmp(&b.memory_bytes)
                        .then_with(|| a.cpu_percent.total_cmp(&b.cpu_percent)),
                    ProcessSortBy::Pid => a.pid.cmp(&b.pid),
                    ProcessSortBy::Name => a
                        .name
                        .to_ascii_lowercase()
                        .cmp(&b.name.to_ascii_lowercase()),
                };
                if st.descending {
                    ord.reverse()
                } else {
                    ord
                }
            });

            (list, st.selected_pid, total)
        };

        if filtered.len() == total_count {
            self.count_pill
                .set_text(&format!("{total_count} processes"));
        } else {
            self.count_pill
                .set_text(&format!("{} / {} shown", filtered.len(), total_count));
        }

        let mut selected_pos: Option<u32> = None;
        let mut selected_info: Option<ProcessInfo> = None;
        let objects: Vec<ProcessRowObject> = filtered
            .into_iter()
            .enumerate()
            .map(|(idx, info)| {
                if selected_pid == Some(info.pid) {
                    selected_pos = Some(idx as u32);
                    selected_info = Some(info.clone());
                }
                ProcessRowObject::new(info)
            })
            .collect();

        self.syncing_selection.set(true);
        let prev_len = self.store.n_items();
        self.store.splice(0, prev_len, &objects);
        if let Some(pos) = selected_pos {
            self.selection.set_selected(pos);
        } else {
            self.selection.set_selected(gtk4::INVALID_LIST_POSITION);
        }
        self.syncing_selection.set(false);

        self.update_inspector(selected_info.as_ref());
    }

    fn update_inspector(&self, info: Option<&ProcessInfo>) {
        if let Some(p) = info {
            self.detail_title
                .set_text(&format!("{}  (PID {})", p.name, p.pid));
            self.detail_meta.set_text(&format!(
                "PID {}  ·  PPID {}  ·  User {}  ·  State {}  ·  Threads {}  ·  Nice {}  ·  CPU {:.1}%  ·  RSS {}",
                p.pid,
                p.ppid,
                p.user,
                p.state.label(),
                p.threads,
                p.nice,
                p.cpu_percent,
                format_bytes(p.memory_bytes)
            ));
            let io_str = match (p.read_bytes, p.write_bytes) {
                (Some(r), Some(w)) => format!(
                    "Disk Read {}  ·  Disk Write {}",
                    format_bytes(r),
                    format_bytes(w)
                ),
                _ => "Disk I/O restricted (insufficient permissions)".to_string(),
            };
            self.detail_io.set_text(&format!(
                "Virtual Memory {}  ·  {}",
                format_bytes(p.virtual_bytes),
                io_str
            ));
            self.detail_cmd
                .set_text(&format!("Command: {}", p.cmdline));

            let manageable = p.pid > 1 && p.pid != std::process::id() as i32;
            self.btn_term.set_sensitive(manageable);
            self.btn_kill.set_sensitive(manageable);
            self.btn_stop.set_sensitive(manageable);
            self.btn_cont.set_sensitive(manageable);
        } else {
            self.detail_title
                .set_text("Select a process to inspect details");
            self.detail_meta
                .set_text("PID —  ·  PPID —  ·  User —  ·  Threads —  ·  Nice —");
            self.detail_io.set_text("Virtual Memory —  ·  Disk I/O —");
            self.detail_cmd.set_text("Command: —");

            self.btn_term.set_sensitive(false);
            self.btn_kill.set_sensitive(false);
            self.btn_stop.set_sensitive(false);
            self.btn_cont.set_sensitive(false);
        }
    }
}

fn confirm_and_send_signal(
    window: &adw::ApplicationWindow,
    toast_overlay: &adw::ToastOverlay,
    proc_info: &ProcessInfo,
    signal: ProcessSignal,
    on_force_refresh: Rc<dyn Fn()>,
) {
    let dialog = adw::AlertDialog::builder()
        .heading(format!("{}?", signal.display_name()))
        .body(format!(
            "Target: {} (PID {}, user {})\n\n{}",
            proc_info.name,
            proc_info.pid,
            proc_info.user,
            signal.description()
        ))
        .build();

    dialog.add_response("cancel", "Cancel");
    dialog.add_response("confirm", signal.display_name());
    dialog.set_default_response(Some("cancel"));
    dialog.set_close_response("cancel");

    if matches!(signal, ProcessSignal::Terminate | ProcessSignal::Kill) {
        dialog.set_response_appearance("confirm", adw::ResponseAppearance::Destructive);
    } else {
        dialog.set_response_appearance("confirm", adw::ResponseAppearance::Suggested);
    }

    let pid = proc_info.pid;
    let name = proc_info.name.clone();
    let toast = toast_overlay.clone();

    dialog.connect_response(None, move |_dlg, response| {
        if response == "confirm" {
            let msg = match send_process_signal(pid, signal) {
                Ok(()) => {
                    on_force_refresh();
                    format!("Sent {} to {} (PID {})", signal.display_name(), name, pid)
                }
                Err(err) => format!("Could not signal {name} (PID {pid}): {err}"),
            };
            toast.add_toast(adw::Toast::new(&msg));
        }
    });

    dialog.present(Some(window));
}

fn make_name_column() -> gtk4::ColumnViewColumn {
    let factory = gtk4::SignalListItemFactory::new();
    factory.connect_setup(|_, item| {
        let Some(item) = item.downcast_ref::<gtk4::ListItem>() else { return };
        let lbl = gtk4::Label::new(None);
        lbl.set_xalign(0.0);
        lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        lbl.set_margin_start(6);
        lbl.set_margin_end(6);
        lbl.set_margin_top(4);
        lbl.set_margin_bottom(4);
        item.set_child(Some(&lbl));
    });
    factory.connect_bind(|_, item| {
        let Some(item) = item.downcast_ref::<gtk4::ListItem>() else { return };
        let Some(lbl) = item.child().and_then(|c| c.downcast::<gtk4::Label>().ok()) else { return };
        if let Some(obj) = item.item().and_then(|o| o.downcast::<ProcessRowObject>().ok()) {
            if let Some(info) = obj.info() {
                lbl.set_text(&info.name);
            }
        }
    });

    let col = gtk4::ColumnViewColumn::new(Some("PROCESS"), Some(factory));
    col.set_expand(true);
    col.set_resizable(true);
    col
}

fn make_text_column<F>(
    title: &str,
    fixed_width: i32,
    expand: bool,
    xalign: f32,
    extractor: F,
) -> gtk4::ColumnViewColumn
where
    F: Fn(&ProcessInfo) -> String + 'static,
{
    let factory = gtk4::SignalListItemFactory::new();
    factory.connect_setup(move |_, item| {
        let Some(item) = item.downcast_ref::<gtk4::ListItem>() else { return };
        let lbl = gtk4::Label::new(None);
        lbl.set_xalign(xalign);
        lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        lbl.add_css_class("sysscope-mono-sm");
        lbl.set_margin_start(6);
        lbl.set_margin_end(6);
        lbl.set_margin_top(4);
        lbl.set_margin_bottom(4);
        item.set_child(Some(&lbl));
    });
    factory.connect_bind(move |_, item| {
        let Some(item) = item.downcast_ref::<gtk4::ListItem>() else { return };
        let Some(lbl) = item.child().and_then(|c| c.downcast::<gtk4::Label>().ok()) else { return };
        if let Some(obj) = item.item().and_then(|o| o.downcast::<ProcessRowObject>().ok()) {
            if let Some(info) = obj.info() {
                lbl.set_text(&extractor(&info));
            }
        }
    });

    let col = gtk4::ColumnViewColumn::new(Some(title), Some(factory));
    if !expand {
        col.set_fixed_width(fixed_width);
    }
    col.set_expand(expand);
    col.set_resizable(true);
    col
}
