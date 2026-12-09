use std::cell::{Cell, RefCell};
use std::env;
use std::fs::{File, OpenOptions, TryLockError};
use std::io::{self, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

use celer::currency::{Conversion, Converted, Rates};
use celer::query::{Query, classify};
use futures_channel::oneshot;
use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use gtk_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};

use crate::apps::{self, App};

type RateRequest = (Conversion, oneshot::Sender<Result<Converted, &'static str>>);

#[derive(Clone)]
enum Action {
    Open(gio::AppInfo),
    Copy(String),
}

struct Launcher {
    window: gtk::Window,
    search: gtk::SearchEntry,
    section: gtk::Label,
    rows: gtk::ListBox,
    action_hint: gtk::Box,
    action_label: gtk::Label,
    apps: Vec<App>,
    actions: RefCell<Vec<Option<Action>>>,
    currency: String,
    revision: Cell<u64>,
    pending: RefCell<Option<glib::JoinHandle<()>>>,
    worker: RefCell<Option<mpsc::Sender<RateRequest>>>,
}

pub enum Mode {
    Spotlight(String),
    Launchpad,
}

pub fn run(mode: Mode) -> Result<(), Box<dyn std::error::Error>> {
    let _session_lock = match lock_session() {
        Ok(lock) => lock,
        Err(error) if error.kind() == io::ErrorKind::WouldBlock => return Ok(()),
        Err(error) => return Err(error.into()),
    };
    gtk::init()?;
    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    window.set_title("Celer");
    window.set_decorated(false);
    match mode {
        Mode::Spotlight(_) => {
            window.set_widget_name("celer");
            window.set_app_paintable(true);
            window.set_resizable(false);
            window.set_default_size(660, -1);
        }
        Mode::Launchpad => window.set_widget_name("celer-launchpad"),
    }
    let user_style = glib::user_config_dir().join("celer/style.css");
    if let Some(screen) = gtk::prelude::WidgetExt::screen(&window) {
        if let Some(visual) = screen.rgba_visual() {
            window.set_visual(Some(&visual));
        }
        let style = gtk::CssProvider::new();
        style.load_from_data(include_bytes!("../assets/launcher.css"))?;
        gtk::StyleContext::add_provider_for_screen(
            &screen,
            &style,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        if user_style.is_file() {
            let style = gtk::CssProvider::new();
            match style.load_from_file(&gio::File::for_path(&user_style)) {
                Ok(()) => gtk::StyleContext::add_provider_for_screen(
                    &screen,
                    &style,
                    gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
                ),
                Err(error) => eprintln!("Celer: {}: {error}", user_style.display()),
            }
        }
    }
    if gtk_layer_shell::is_supported() {
        window.init_layer_shell();
        window.set_layer(Layer::Overlay);
        window.set_keyboard_mode(KeyboardMode::Exclusive);
        match mode {
            Mode::Spotlight(_) => {
                window.set_namespace("celer");
                if env::var_os("MANGO_INSTANCE_SIGNATURE").is_some() && !user_style.is_file() {
                    crate::blur::attach(&window);
                }
            }
            Mode::Launchpad => {
                window.set_namespace("celer-launchpad");
                for edge in [Edge::Top, Edge::Right, Edge::Bottom, Edge::Left] {
                    window.set_anchor(edge, true);
                }
                // Fill the usable output without covering the space reserved by the bar.
                window.set_exclusive_zone(0);
            }
        }
    } else if matches!(mode, Mode::Launchpad) {
        window.maximize();
    } else {
        window.set_position(gtk::WindowPosition::Center);
    }

    match mode {
        Mode::Spotlight(currency) => spotlight(window, currency),
        Mode::Launchpad => crate::launchpad::run(window),
    }
    Ok(())
}

fn spotlight(window: gtk::Window, currency: String) {
    let panel = gtk::Box::new(gtk::Orientation::Vertical, 0);
    panel.set_widget_name("celer-panel");
    window.add(&panel);
    animate_entry(&panel, 160, 0);

    let search = gtk::SearchEntry::new();
    search.set_widget_name("celer-search");
    if let Some(accessible) = search.accessible() {
        accessible.set_name("Search apps, calculate, or convert currency");
    }
    search.set_max_length(256);
    let header = gtk::Overlay::new();
    header.add(&search);
    let placeholder = gtk::Label::new(Some("Search…"));
    placeholder.set_widget_name("celer-placeholder");
    placeholder.set_halign(gtk::Align::Start);
    placeholder.set_valign(gtk::Align::Center);
    header.add_overlay(&placeholder);
    header.set_overlay_pass_through(&placeholder, true);
    let hint = placeholder.downgrade();
    search.connect_changed(move |search| {
        if let Some(hint) = hint.upgrade() {
            hint.set_visible(search.text().is_empty());
        }
    });
    panel.pack_start(&header, false, true, 0);

    let section = result_label("Applications");
    section.set_widget_name("celer-section");
    panel.pack_start(&section, false, true, 0);

    let rows = gtk::ListBox::new();
    rows.set_widget_name("celer-results");
    rows.set_selection_mode(gtk::SelectionMode::Single);
    rows.set_activate_on_single_click(true);
    let scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
    scroll.set_widget_name("celer-scroll");
    scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroll.set_min_content_height(306);
    scroll.set_max_content_height(360);
    scroll.set_propagate_natural_height(true);
    scroll.add(&rows);
    panel.pack_start(&scroll, true, true, 0);

    let footer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    footer.set_widget_name("celer-footer");
    let (close_hint, _) = key_hint("Close", "Esc");
    footer.pack_start(&close_hint, false, false, 0);
    let (action_hint, action_label) = key_hint("Open application", "Enter");
    action_hint.show_all();
    action_hint.set_no_show_all(true);
    footer.pack_end(&action_hint, false, false, 0);
    panel.pack_start(&footer, false, true, 0);

    let launcher = Rc::new(Launcher {
        window,
        search,
        section,
        rows,
        action_hint,
        action_label,
        apps: apps::installed(),
        actions: RefCell::new(Vec::new()),
        currency,
        revision: Cell::new(0),
        pending: RefCell::new(None),
        worker: RefCell::new(None),
    });
    launcher.connect();
    launcher.refresh();
    launcher.window.show_all();
    launcher.search.grab_focus();
    gtk::main();
}

pub(super) fn animate_entry(panel: &gtk::Box, duration_ms: u32, slide_px: i32) {
    if !matches!(env::var("CELER_ANIMATE").as_deref(), Ok("1"))
        || !gtk::Settings::default()
            .is_some_and(|settings| settings.property::<bool>("gtk-enable-animations"))
    {
        return;
    }

    let top = panel.margin_top();
    let bottom = panel.margin_bottom();
    let start = Cell::new(None);
    panel.set_opacity(0.0);
    if slide_px != 0 {
        panel.set_margin_top(top + slide_px);
        panel.set_margin_bottom(bottom - slide_px);
    }
    panel.add_tick_callback(move |panel, clock| {
        let now = clock.frame_time();
        let start = start.get().unwrap_or_else(|| {
            start.set(Some(now));
            now
        });
        let progress = ((now - start) as f64 / (f64::from(duration_ms) * 1_000.0)).min(1.0);
        let remaining = (1.0 - progress).powi(3);
        panel.set_opacity(1.0 - remaining);
        if slide_px != 0 {
            let offset = (f64::from(slide_px) * remaining).round() as i32;
            panel.set_margin_top(top + offset);
            panel.set_margin_bottom(bottom - offset);
        }
        if progress == 1.0 {
            glib::ControlFlow::Break
        } else {
            glib::ControlFlow::Continue
        }
    });
}

impl Launcher {
    fn connect(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        self.search.connect_changed(move |_| {
            if let Some(launcher) = weak.upgrade() {
                launcher.refresh();
            }
        });
        let weak = Rc::downgrade(self);
        self.search.connect_activate(move |_| {
            if let Some(launcher) = weak.upgrade()
                && let Some(row) = launcher.rows.selected_row()
            {
                launcher.activate(&row);
            }
        });
        let weak = Rc::downgrade(self);
        self.rows.connect_row_activated(move |_, row| {
            if let Some(launcher) = weak.upgrade() {
                launcher.activate(row);
            }
        });
        let weak = Rc::downgrade(self);
        self.window.connect_key_press_event(move |window, event| {
            let key = event.keyval();
            if key == gdk::keys::constants::Escape {
                window.close();
                return glib::Propagation::Stop;
            }
            if let Some(launcher) = weak.upgrade() {
                if (key == gdk::keys::constants::Return || key == gdk::keys::constants::KP_Enter)
                    && let Some(row) = launcher.rows.selected_row()
                {
                    launcher.activate(&row);
                    return glib::Propagation::Stop;
                }
                if key == gdk::keys::constants::Down {
                    launcher.select_relative(1);
                    return glib::Propagation::Stop;
                }
                if key == gdk::keys::constants::Up {
                    launcher.select_relative(-1);
                    return glib::Propagation::Stop;
                }
            }
            glib::Propagation::Proceed
        });
        let weak = self.window.downgrade();
        self.search.connect_stop_search(move |_| {
            if let Some(window) = weak.upgrade() {
                window.close();
            }
        });
        self.window.connect_destroy(|_| gtk::main_quit());
    }

    fn refresh(self: &Rc<Self>) {
        let revision = self.revision.get() + 1;
        self.revision.set(revision);
        if let Some(pending) = self.pending.borrow_mut().take() {
            pending.abort();
        }
        let text = self.search.text();
        match classify(&text, &self.currency) {
            Query::Apps(phrase) => {
                self.section.set_text("Applications");
                self.clear();
                for app in apps::matches(&self.apps, phrase).into_iter().take(9) {
                    let image = if let Some(icon) = app.info.icon() {
                        gtk::Image::from_gicon(&icon, gtk::IconSize::LargeToolbar)
                    } else {
                        symbol("application-x-executable-symbolic")
                    };
                    self.append(&app.name, None, image, Some(Action::Open(app.info.clone())));
                }
                if self.actions.borrow().is_empty() {
                    self.status("No applications found");
                }
            }
            Query::Arithmetic(result) => {
                self.section.set_text("Calculator");
                self.show_result(&result, None, &result);
            }
            Query::Invalid(message) => {
                self.section.set_text("Input");
                self.status(message);
            }
            Query::Currency(request) => {
                self.section.set_text("Currency conversion");
                self.status("Looking up the exchange rate…");
                let weak = Rc::downgrade(self);
                glib::timeout_add_local_once(Duration::from_millis(220), move || {
                    if let Some(launcher) = weak.upgrade()
                        && launcher.revision.get() == revision
                    {
                        launcher.convert(request, revision);
                    }
                });
            }
        }
    }

    fn convert(self: &Rc<Self>, request: Conversion, revision: u64) {
        let (reply, response) = oneshot::channel();
        let mut worker = self.worker.borrow_mut();
        let sender = worker.get_or_insert_with(|| {
            let (sender, receiver) = mpsc::channel::<RateRequest>();
            std::thread::spawn(move || {
                let mut rates = Rates::default();
                for (request, reply) in receiver {
                    if !reply.is_canceled() {
                        let _ = reply.send(rates.convert(&request));
                    }
                }
            });
            sender
        });
        if sender.send((request.clone(), reply)).is_err() {
            self.status("Could not start the exchange lookup");
            return;
        }
        let weak = Rc::downgrade(self);
        let pending = glib::MainContext::default().spawn_local(async move {
            let result = response.await;
            if let Some(launcher) = weak.upgrade()
                && launcher.revision.get() == revision
            {
                match result {
                    Ok(Ok(converted)) => {
                        let value = format!("{} {}", converted.amount, request.quote);
                        let source = request.source();
                        let detail = converted.date.map_or(source.clone(), |date| {
                            format!("{source} · Frankfurter reference rate · {date}")
                        });
                        launcher.show_result(&value, Some(&detail), &value);
                    }
                    Ok(Err(message)) => launcher.status(message),
                    Err(_) => launcher.status("Exchange lookup stopped"),
                }
            }
        });
        self.pending.replace(Some(pending));
    }

    fn clear(&self) {
        for child in self.rows.children() {
            self.rows.remove(&child);
        }
        self.actions.borrow_mut().clear();
        self.action_hint.hide();
    }

    fn append(&self, title: &str, detail: Option<&str>, icon: gtk::Image, action: Option<Action>) {
        let row = gtk::ListBoxRow::new();
        row.set_selectable(action.is_some());
        row.set_activatable(action.is_some());
        let content = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        icon.set_pixel_size(22);
        icon.set_size_request(24, -1);
        content.pack_start(&icon, false, false, 0);
        let labels = gtk::Box::new(gtk::Orientation::Vertical, 2);
        let primary = result_label(title);
        labels.pack_start(&primary, false, false, 0);
        if let Some(detail) = detail {
            let label = result_label(detail);
            label.style_context().add_class("detail");
            labels.pack_start(&label, false, false, 0);
        }
        content.pack_start(&labels, true, true, 0);
        row.add(&content);
        let mut actions = self.actions.borrow_mut();
        let hint = match &action {
            Some(Action::Open(_)) => Some("Open application"),
            Some(Action::Copy(_)) => Some("Copy result"),
            None => None,
        };
        let first_hint = hint.filter(|_| actions.is_empty());
        actions.push(action);
        self.rows.add(&row);
        row.show_all();
        if let Some(hint) = first_hint {
            self.rows.select_row(Some(&row));
            self.action_label.set_text(hint);
            self.action_hint.show();
        }
    }

    fn status(&self, message: &str) {
        self.clear();
        self.append(message, None, symbol("dialog-information-symbolic"), None);
    }

    fn show_result(&self, value: &str, detail: Option<&str>, clipboard: &str) {
        self.clear();
        self.append(
            value,
            detail,
            symbol("accessories-calculator-symbolic"),
            Some(Action::Copy(clipboard.to_owned())),
        );
    }

    fn select_relative(&self, direction: i32) {
        let count = self.actions.borrow().len() as i32;
        if count == 0 {
            return;
        }
        let selected = self.rows.selected_row().map_or(0, |row| row.index());
        if let Some(row) = self
            .rows
            .row_at_index((selected + direction).rem_euclid(count))
        {
            self.rows.select_row(Some(&row));
        }
    }

    fn activate(&self, row: &gtk::ListBoxRow) {
        let action = self
            .actions
            .borrow()
            .get(row.index() as usize)
            .cloned()
            .flatten();
        let result = match action {
            Some(Action::Open(app)) => {
                apps::launch(&self.window, &app).map_err(|error| error.to_string())
            }
            Some(Action::Copy(value)) => copy(&value).map_err(|error| error.to_string()),
            None => return,
        };
        if let Err(error) = result {
            self.status(&error);
        } else {
            self.window.close();
        }
    }
}

fn key_hint(action: &str, key: &str) -> (gtk::Box, gtk::Label) {
    let hint = gtk::Box::new(gtk::Orientation::Horizontal, 7);
    let label = gtk::Label::new(Some(action));
    let keycap = gtk::Label::new(Some(key));
    keycap.set_valign(gtk::Align::Center);
    keycap.style_context().add_class("celer-keycap");
    hint.pack_start(&label, false, false, 0);
    hint.pack_start(&keycap, false, false, 0);
    (hint, label)
}

fn result_label(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    label
}

fn symbol(name: &str) -> gtk::Image {
    gtk::Image::from_icon_name(Some(name), gtk::IconSize::LargeToolbar)
}

fn lock_session() -> io::Result<Option<File>> {
    let (Some(runtime), Some(display)) = (
        env::var_os("XDG_RUNTIME_DIR"),
        env::var_os("WAYLAND_DISPLAY"),
    ) else {
        return Ok(None);
    };
    let display = Path::new(&display)
        .file_name()
        .unwrap_or(display.as_os_str());
    let lock = Path::new(&runtime).join(format!("celer-{}.lock", display.to_string_lossy()));
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(lock)?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Err(io::ErrorKind::WouldBlock.into()),
        Err(TryLockError::Error(error)) => Err(error),
    }
}

fn copy(value: &str) -> io::Result<()> {
    let mut child = Command::new("wl-copy")
        .args(["--type", "text/plain;charset=utf-8"])
        .stdin(Stdio::piped())
        .spawn()?;
    let result = child
        .stdin
        .take()
        .expect("piped stdin")
        .write_all(value.as_bytes());
    let status = child.wait()?;
    result?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other("Could not copy the result"))
    }
}
