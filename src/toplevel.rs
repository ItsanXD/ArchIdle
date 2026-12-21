//! Window list through wlr-foreign-toplevel-management.

use anyhow::{Context, Result};
use std::collections::HashMap;
use wayland_client::{
    backend::ObjectId,
    event_created_child,
    globals::{registry_queue_init, GlobalListContents},
    protocol::wl_registry,
    Connection, Dispatch, Proxy, QueueHandle,
};
use wayland_protocols_wlr::foreign_toplevel::v1::client::{
    zwlr_foreign_toplevel_handle_v1::{self as handle, ZwlrForeignToplevelHandleV1},
    zwlr_foreign_toplevel_manager_v1::{self as manager, ZwlrForeignToplevelManagerV1},
};

/// app_id and fullscreen flag for each window.
#[derive(Default)]
struct State(HashMap<ObjectId, (String, bool)>);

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

impl Dispatch<ZwlrForeignToplevelManagerV1, ()> for State {
    fn event(
        _: &mut Self,
        _: &ZwlrForeignToplevelManagerV1,
        _: manager::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }

    event_created_child!(State, ZwlrForeignToplevelManagerV1, [
        manager::EVT_TOPLEVEL_OPCODE => (ZwlrForeignToplevelHandleV1, ()),
    ]);
}

impl Dispatch<ZwlrForeignToplevelHandleV1, ()> for State {
    fn event(
        state: &mut Self,
        proxy: &ZwlrForeignToplevelHandleV1,
        event: handle::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            handle::Event::AppId { app_id } => state.0.entry(proxy.id()).or_default().0 = app_id,
            handle::Event::State { state: flags } => {
                let fullscreen = flags.chunks_exact(4).any(|b| {
                    u32::from_ne_bytes([b[0], b[1], b[2], b[3]])
                        == handle::State::Fullscreen as u32
                });
                state.0.entry(proxy.id()).or_default().1 = fullscreen;
            }
            handle::Event::Closed => {
                state.0.remove(&proxy.id());
            }
            _ => {}
        }
    }
}

/// Lists windows on all workspaces or tags.
pub fn windows() -> Result<Vec<(String, bool)>> {
    let conn = Connection::connect_to_env().context("cannot connect to the Wayland display")?;
    let (globals, mut queue) =
        registry_queue_init::<State>(&conn).context("cannot list Wayland globals")?;
    let _manager: ZwlrForeignToplevelManagerV1 = globals
        .bind(&queue.handle(), 2..=3, ())
        .context("the compositor does not offer foreign toplevel management")?;
    let mut state = State::default();
    queue.roundtrip(&mut state).context("cannot read the window list")?;
    Ok(state.0.into_values().collect())
}
