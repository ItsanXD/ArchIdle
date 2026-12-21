//! Native idle detection through ext-idle-notify-v1 version 2.

use anyhow::{bail, Context, Result};
use async_channel::Sender;
use wayland_client::{
    delegate_noop,
    globals::{registry_queue_init, GlobalListContents},
    protocol::{wl_registry, wl_seat::WlSeat},
    Connection, Dispatch, QueueHandle,
};
use wayland_protocols::ext::idle_notify::v1::client::{
    ext_idle_notification_v1::{self, ExtIdleNotificationV1},
    ext_idle_notifier_v1::ExtIdleNotifierV1,
};

#[derive(Debug)]
pub enum IdleEvent {
    Idled,
    Resumed,
    Failed(String),
}

struct State {
    tx: Sender<IdleEvent>,
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(State: ignore WlSeat);
delegate_noop!(State: ExtIdleNotifierV1);

impl Dispatch<ExtIdleNotificationV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &ExtIdleNotificationV1,
        event: ext_idle_notification_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let event = match event {
            ext_idle_notification_v1::Event::Idled => IdleEvent::Idled,
            ext_idle_notification_v1::Event::Resumed => IdleEvent::Resumed,
            _ => return,
        };
        // The channel is unbounded; this only fails during shutdown.
        let _ = state.tx.send_blocking(event);
    }
}

/// Performs all protocol setup on the caller's thread, so that errors are
/// reported at startup, then dispatches events on a background thread.
pub fn start(timeout_ms: u32, tx: Sender<IdleEvent>) -> Result<()> {
    let conn = Connection::connect_to_env().context("cannot connect to the Wayland display")?;
    let (globals, mut queue) =
        registry_queue_init::<State>(&conn).context("cannot list Wayland globals")?;
    let qh = queue.handle();

    let version = globals.contents().with_list(|list| {
        list.iter()
            .find(|g| g.interface == "ext_idle_notifier_v1")
            .map(|g| g.version)
    });
    match version {
        None => bail!("the compositor does not offer ext-idle-notify-v1"),
        Some(v) if v < 2 => {
            bail!("ext-idle-notify-v1 version 2 is required, compositor offers version {v}")
        }
        Some(_) => {}
    }

    let notifier: ExtIdleNotifierV1 = globals
        .bind(&qh, 2..=2, ())
        .context("cannot bind ext-idle-notify-v1 version 2")?;
    let seat: WlSeat = globals
        .bind(&qh, 1..=1, ())
        .context("no usable Wayland seat found")?;
    // Input-only: idle inhibitors are ignored.
    let notification = notifier.get_input_idle_notification(timeout_ms, &seat, &qh, ());

    let mut state = State { tx };
    queue
        .roundtrip(&mut state)
        .context("the compositor rejected the idle notification")?;

    std::thread::Builder::new()
        .name("wayland-idle".into())
        .spawn(move || {
            // Keep the protocol objects together with the queue.
            let _objects = (conn, notifier, seat, notification);
            loop {
                if let Err(e) = queue.blocking_dispatch(&mut state) {
                    let _ = state.tx.send_blocking(IdleEvent::Failed(e.to_string()));
                    break;
                }
            }
        })
        .context("cannot start the Wayland thread")?;
    Ok(())
}
