use std::cell::RefCell;
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{gdk, gio, glib};

use crate::apps::{self, App};

struct Launchpad {
    window: gtk::Window,
    search: gtk::SearchEntry,
    grid: gtk::FlowBox,
    status: gtk::Label,
    apps: Vec<App>,
    results: RefCell<Vec<gio::AppInfo>>,
}

pub fn run(window: gtk::Window) {
    let panel = gtk::Box::new(gtk::Orientation::Vertical, 12);
    panel.set_widget_name("celer-launchpad-panel");
    panel.set_margin_start(24);
    panel.set_margin_end(24);
    panel.set_margin_top(28);
    panel.set_margin_bottom(24);
    window.add(&panel);
    crate::launcher::animate_entry(&panel, 240, 24);

    let search = gtk::SearchEntry::new();
    search.set_widget_name("celer-launchpad-search");
    search.set_placeholder_text(Some("Search apps…"));
    search.set_max_length(256);
    search.set_width_chars(42);
    search.set_halign(gtk::Align::Center);
    if let Some(accessible) = search.accessible() {
        accessible.set_name("Search applications");
    }
    panel.pack_start(&search, false, false, 0);

    let status = gtk::Label::new(None);
    status.set_widget_name("celer-launchpad-status");
    status.set_no_show_all(true);
    status.set_line_wrap(true);
    panel.pack_start(&status, false, false, 0);

    let grid = gtk::FlowBox::new();
    grid.set_widget_name("celer-launchpad-grid");
    grid.set_selection_mode(gtk::SelectionMode::Single);
    grid.set_activate_on_single_click(true);
    grid.set_homogeneous(true);
    grid.set_max_children_per_line(8);
    grid.set_row_spacing(12);
    grid.set_column_spacing(14);
    grid.set_halign(gtk::Align::Center);
    grid.set_valign(gtk::Align::Start);

    let scroll = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
    scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroll.add(&grid);
    grid.set_vadjustment(&scroll.vadjustment());
    panel.pack_start(&scroll, true, true, 0);

    let launchpad = Rc::new(Launchpad {
        window,
        search,
        grid,
        status,
        apps: apps::installed(),
        results: RefCell::new(Vec::new()),
    });
    launchpad.connect();
    launchpad.refresh();
    launchpad.window.show_all();
    launchpad.search.grab_focus();
    gtk::main();
}

impl Launchpad {
    fn connect(self: &Rc<Self>) {
        let view = Rc::downgrade(self);
        self.search.connect_changed(move |_| {
            if let Some(view) = view.upgrade() {
                view.refresh();
            }
        });

        let view = Rc::downgrade(self);
        self.search.connect_activate(move |_| {
            if let Some(view) = view.upgrade() {
                view.activate(0);
            }
        });

        let view = Rc::downgrade(self);
        self.grid.connect_child_activated(move |_, child| {
            if let Some(view) = view.upgrade() {
                view.activate(child.index() as usize);
            }
        });

        let grid = self.grid.downgrade();
        self.search.connect_key_press_event(move |_, event| {
            if event.keyval() == gdk::keys::constants::Down
                && let Some(grid) = grid.upgrade()
                && let Some(child) = grid.child_at_index(0)
            {
                grid.select_child(&child);
                child.grab_focus();
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });

        let window = self.window.downgrade();
        self.search.connect_stop_search(move |_| {
            if let Some(window) = window.upgrade() {
                window.close();
            }
        });

        let view = Rc::downgrade(self);
        self.window.connect_key_press_event(move |window, event| {
            use gdk::keys::constants::{Escape as ESCAPE, KP_Enter as KP_ENTER, Return as RETURN};

            match event.keyval() {
                ESCAPE => window.close(),
                RETURN | KP_ENTER => {
                    if let Some(view) = view.upgrade() {
                        let index = if view.search.has_focus() {
                            0
                        } else {
                            view.grid
                                .selected_children()
                                .first()
                                .map_or(0, |child| child.index() as usize)
                        };
                        view.activate(index);
                    }
                }
                _ => return glib::Propagation::Proceed,
            }
            glib::Propagation::Stop
        });
        self.window.connect_destroy(|_| gtk::main_quit());
    }

    fn refresh(&self) {
        for child in self.grid.children() {
            self.grid.remove(&child);
        }
        let mut results = self.results.borrow_mut();
        results.clear();
        for app in apps::matches(&self.apps, &self.search.text()) {
            self.grid.insert(&tile(app), -1);
            results.push(app.info.clone());
        }
        self.grid.show_all();
        self.status.set_text("No applications found");
        self.status.set_visible(results.is_empty());
    }

    fn activate(&self, index: usize) {
        let app = self.results.borrow().get(index).cloned();
        if let Some(app) = app {
            match apps::launch(&self.window, &app) {
                Ok(()) => self.window.close(),
                Err(error) => {
                    self.status.set_text(&error.to_string());
                    self.status.show();
                }
            }
        }
    }
}

fn tile(app: &App) -> gtk::FlowBoxChild {
    let tile = gtk::FlowBoxChild::new();
    tile.set_tooltip_text(Some(&app.name));

    let content = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let icon = app.info.icon().map_or_else(
        || {
            gtk::Image::from_icon_name(
                Some("application-x-executable-symbolic"),
                gtk::IconSize::Dialog,
            )
        },
        |icon| gtk::Image::from_gicon(&icon, gtk::IconSize::Dialog),
    );
    icon.set_pixel_size(48);
    content.pack_start(&icon, false, false, 0);

    let label = gtk::Label::new(Some(&app.name));
    label.set_justify(gtk::Justification::Center);
    label.set_line_wrap(true);
    label.set_line_wrap_mode(gtk::pango::WrapMode::WordChar);
    label.set_lines(2);
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    label.set_width_chars(12);
    label.set_max_width_chars(12);
    content.pack_start(&label, false, false, 0);
    tile.add(&content);
    tile
}
