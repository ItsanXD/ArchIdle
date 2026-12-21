mod animation;
mod browser;
mod config;
mod idle;
mod overlay;
mod toplevel;

use anyhow::{anyhow, Context, Result};
use browser::Compositor;
use config::{BrowserProtection, Config};
use idle::IdleEvent;
use overlay::Overlays;
use std::{
    cell::Cell,
    os::linux::net::SocketAddrExt,
    os::unix::net::{SocketAddr, UnixListener},
    process::ExitCode,
    rc::Rc,
};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("archidle: error: {e:#}");
            ExitCode::FAILURE
        }
    }
}

/// Holds an abstract Unix socket named after this user's runtime directory.
/// The kernel releases it when the process exits, so it is never left stale.
fn single_instance() -> Result<UnixListener> {
    let dir = std::env::var("XDG_RUNTIME_DIR").unwrap_or_default();
    let addr = SocketAddr::from_abstract_name(format!("archidle:{dir}").as_bytes())?;
    match UnixListener::bind_addr(&addr) {
        Ok(listener) => Ok(listener),
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
            anyhow::bail!("another ArchIdle instance is already running")
        }
        Err(e) => Err(e).context("cannot create the single-instance lock"),
    }
}

fn run() -> Result<()> {
    let _lock = single_instance()?;
    let compositor = Compositor::detect()?;
    let config = Config::load()?;

    // Wayland only: never let GTK fall back to X11.
    gdk4::set_allowed_backends("wayland");
    gtk4::init().context("cannot initialise GTK on Wayland")?;
    let overlays = Overlays::new(config.animation.clone())?;

    let (tx, rx) = async_channel::unbounded();
    idle::start(config.idle.timeout_ms(), tx)?;

    if compositor == Compositor::Niri && config.browser_protection.enabled {
        eprintln!(
            "archidle: note: fullscreen detection on niri may rely on a window-size \
             heuristic and is not guaranteed"
        );
    }
    eprintln!(
        "archidle: running on {compositor:?}, timeout {} min",
        config.idle.timeout_minutes
    );

    if !compositor.can_inspect_windows() && config.browser_protection.enabled {
        eprintln!("archidle: warning: browser protection is not available on KWin");
    }

    let main_loop = glib::MainLoop::new(None, false);
    let quit = main_loop.clone();
    let failure = Rc::new(std::cell::RefCell::new(None));
    let failed = failure.clone();
    // Bumped on every idle/resume, which cancels older checking tasks.
    let generation = Rc::new(Cell::new(0u64));

    glib::spawn_future_local(async move {
        while let Ok(event) = rx.recv().await {
            generation.set(generation.get() + 1);
            match event {
                IdleEvent::Idled => {
                    glib::spawn_future_local(activate(
                        overlays.clone(),
                        compositor,
                        config.browser_protection.clone(),
                        generation.clone(),
                    ));
                }
                IdleEvent::Resumed => overlays.hide(),
                IdleEvent::Failed(e) => {
                    overlays.hide();
                    *failed.borrow_mut() = Some(e);
                    quit.quit();
                    break;
                }
            }
        }
    });

    main_loop.run();
    let error = failure.borrow_mut().take();
    match error {
        Some(e) => Err(anyhow!("lost the Wayland connection: {e}")),
        None => Ok(()),
    }
}

/// Shows the screensaver once no protected browser is fullscreen. Gives up as
/// soon as the idle period it was started for has ended.
async fn activate(
    overlays: Overlays,
    compositor: Compositor,
    protection: BrowserProtection,
    generation: Rc<Cell<u64>>,
) {
    let mine = generation.get();
    while protection.enabled && compositor.can_inspect_windows() {
        let cfg = protection.clone();
        // IPC runs on a worker thread so the GTK thread never blocks.
        let result = gtk4::gio::spawn_blocking(move || {
            browser::fullscreen_browser(compositor, &cfg)
        })
        .await;
        if generation.get() != mine {
            return;
        }
        match result {
            Ok(Ok(false)) => break,
            Ok(Ok(true)) => {}
            // Fail safe: do not cover a possible video when the state is unknown.
            Ok(Err(e)) => eprintln!("archidle: browser check failed, not activating: {e:#}"),
            Err(_) => eprintln!("archidle: browser check crashed, not activating"),
        }
        glib::timeout_future_seconds(protection.check_interval_seconds).await;
        if generation.get() != mine {
            return;
        }
    }
    overlays.show();
}
