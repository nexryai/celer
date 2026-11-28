use std::cell::RefCell;
use std::f64::consts::{FRAC_PI_2, PI};

use gtk::prelude::*;
use gtk::{cairo, gdk, glib};

pub fn attach(window: &gtk::Window) {
    let mask = RefCell::new(None::<BlurMask>);
    window.connect_draw(move |window, _| {
        if let Some(parent) = window.window() {
            let mut mask = mask.borrow_mut();
            let size = (window.allocated_width(), window.allocated_height());
            if mask
                .get_or_insert_with(|| BlurMask::new(&parent, size))
                .paint(size, parent.scale_factor())
            {
                // Commit the parent again after the subsurface buffer is mapped.
                let window = window.downgrade();
                glib::idle_add_local_once(move || {
                    if let Some(window) = window.upgrade() {
                        window.queue_draw();
                    }
                });
            }
        }
        glib::Propagation::Proceed
    });
}

struct BlurMask {
    surface: gdk::Window,
    painted: Option<((i32, i32), i32)>,
}

impl BlurMask {
    fn new(parent: &gdk::Window, (width, height): (i32, i32)) -> Self {
        let attributes = gdk::WindowAttr {
            window_type: gdk::WindowType::Subsurface,
            visual: Some(parent.visual()),
            width,
            height,
            ..Default::default()
        };
        let surface = gdk::Window::new(None, &attributes);
        surface.set_transient_for(parent);
        surface.input_shape_combine_region(&cairo::Region::create(), 0, 0);
        surface.show();
        Self {
            surface,
            painted: None,
        }
    }

    fn paint(&mut self, size: (i32, i32), scale: i32) -> bool {
        if self.painted == Some((size, scale)) {
            return false;
        }
        let (width, height) = size;
        self.surface.resize(width, height);
        let region =
            cairo::Region::create_rectangle(&cairo::RectangleInt::new(0, 0, width, height));
        let Some(frame) = self.surface.begin_draw_frame(&region) else {
            return false;
        };
        if let Some(cr) = frame.cairo_context() {
            // MangoWM uses the topmost buffer's nonzero alpha as its blur mask.
            // Keep that mask inside the default theme's 1px border and 12px radius.
            cr.set_operator(cairo::Operator::Clear);
            let _ = cr.paint();
            cr.set_operator(cairo::Operator::Source);
            cr.set_source_rgba(0.0, 0.0, 0.0, 1.0 / 255.0);
            let (right, bottom) = (f64::from(width) - 12.0, f64::from(height) - 12.0);
            cr.arc(right, 12.0, 11.0, -FRAC_PI_2, 0.0);
            cr.arc(right, bottom, 11.0, 0.0, FRAC_PI_2);
            cr.arc(12.0, bottom, 11.0, FRAC_PI_2, PI);
            cr.arc(12.0, 12.0, 11.0, PI, PI + FRAC_PI_2);
            cr.close_path();
            let _ = cr.fill();
        }
        self.surface.end_draw_frame(&frame);
        self.painted = Some((size, scale));
        true
    }
}

impl Drop for BlurMask {
    fn drop(&mut self) {
        // gdk_window_destroy consumes one GObject reference.
        std::mem::forget(self.surface.clone());
        self.surface.destroy();
    }
}
