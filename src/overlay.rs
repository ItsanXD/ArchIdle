//! One layer-shell overlay per monitor.

use crate::{animation::ParticleSystem, config::Animation};
use glib::ControlFlow;
use gtk4::{prelude::*, DrawingArea, Window};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};

struct Overlay {
    window: Window,
    area: DrawingArea,
    particles: Rc<RefCell<ParticleSystem>>,
}

struct Inner {
    cfg: Animation,
    overlays: Vec<Overlay>,
    timer: Option<glib::SourceId>,
}

#[derive(Clone)]
pub struct Overlays(Rc<RefCell<Inner>>);

impl Overlays {
    pub fn new(cfg: Animation) -> anyhow::Result<Self> {
        if !gtk4_layer_shell::is_supported() {
            anyhow::bail!("layer-shell is not supported by this Wayland session");
        }
        let display = gdk4::Display::default().ok_or_else(|| anyhow::anyhow!("no GDK display"))?;
        let this = Self(Rc::new(RefCell::new(Inner {
            cfg,
            overlays: Vec::new(),
            timer: None,
        })));
        let monitors = display.monitors();
        this.rebuild(&monitors);
        let weak = Rc::downgrade(&this.0);
        monitors.connect_items_changed(move |list, _, _, _| {
            if let Some(inner) = weak.upgrade() {
                Overlays(inner).rebuild(list);
            }
        });
        Ok(this)
    }

    fn visible(&self) -> bool {
        self.0.borrow().timer.is_some()
    }

    fn rebuild(&self, monitors: &gtk4::gio::ListModel) {
        let was_visible = self.visible();
        self.hide();
        let cfg = self.0.borrow().cfg.clone();
        let old = std::mem::take(&mut self.0.borrow_mut().overlays);
        for overlay in old {
            overlay.window.destroy();
        }
        let overlays = (0..monitors.n_items())
            .filter_map(|i| monitors.item(i).and_downcast::<gdk4::Monitor>())
            .enumerate()
            .map(|(i, monitor)| create(&monitor, &cfg, i as u64))
            .collect();
        self.0.borrow_mut().overlays = overlays;
        if was_visible {
            self.show();
        }
    }

    pub fn show(&self) {
        if self.visible() {
            return;
        }
        for o in &self.0.borrow().overlays {
            o.window.present();
        }
        let fps = f64::from(self.0.borrow().cfg.fps.max(1));
        let interval = Duration::from_millis(((1000.0 / fps).round() as u64).max(1));
        let weak = Rc::downgrade(&self.0);
        let mut last = Instant::now();
        let timer = glib::timeout_add_local(interval, move || {
            let Some(inner) = weak.upgrade() else {
                return ControlFlow::Break;
            };
            let dt = last.elapsed().as_secs_f64().min(0.1);
            last = Instant::now();
            for o in &inner.borrow().overlays {
                o.particles.borrow_mut().step(dt);
                o.area.queue_draw();
            }
            ControlFlow::Continue
        });
        self.0.borrow_mut().timer = Some(timer);
    }

    /// Hides every overlay and stops the animation timer.
    pub fn hide(&self) {
        let timer = self.0.borrow_mut().timer.take();
        if let Some(timer) = timer {
            timer.remove();
        }
        for o in &self.0.borrow().overlays {
            o.window.set_visible(false);
        }
    }
}

fn create(monitor: &gdk4::Monitor, cfg: &Animation, index: u64) -> Overlay {
    let window = Window::new();
    window.init_layer_shell();
    window.set_namespace("archidle");
    window.set_layer(Layer::Overlay);
    window.set_monitor(monitor);
    for edge in [Edge::Left, Edge::Right, Edge::Top, Edge::Bottom] {
        window.set_anchor(edge, true);
    }
    // -1: reserve no space, and also cover panels that do.
    window.set_exclusive_zone(-1);
    window.set_keyboard_mode(KeyboardMode::None);
    window.set_cursor_from_name(Some("none"));

    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |d| d.as_nanos() as u64)
        .wrapping_add(index.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let particles = Rc::new(RefCell::new(ParticleSystem::new(cfg, seed)));
    let area = DrawingArea::new();
    let shared = particles.clone();
    area.set_draw_func(move |_, cr, width, height| {
        if let Err(e) = shared.borrow_mut().draw(cr, width, height) {
            eprintln!("archidle: drawing failed: {e}");
        }
    });
    window.set_child(Some(&area));
    Overlay { window, area, particles }
}
