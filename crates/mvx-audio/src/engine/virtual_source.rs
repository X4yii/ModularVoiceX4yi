use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use anyhow::{anyhow, Context as AnyhowContext, Result};
use pipewire as pw;
use pipewire::proxy::ProxyT;
use pw::properties::properties;
use tracing::debug;

use crate::engine::types::{NodeMeta, SAMPLE_RATE};

pub fn create_virtual_source(
    mainloop: &pw::main_loop::MainLoopRc,
    core: &pw::core::CoreRc,
    registry: &pw::registry::RegistryRc,
    nodes: &Rc<RefCell<HashMap<u32, NodeMeta>>>,
    name: &str,
    description: &str,
    quantum: u32,
    lock_quantum: bool,
) -> Result<(
    Option<pw::node::Node>,
    Option<pw::proxy::ProxyListener>,
    u32,
)> {
    // Remove a stale node from a previous crashed daemon.
    if let Some(stale) = nodes.borrow().values().find(|n| n.name == name).cloned() {
        debug!("eliminando nodo virtual previo {}", stale.id);
        let _ = registry.destroy_global(stale.id);
        roundtrip(mainloop, core)?;
    }

    let mut props = properties! {
        "factory.name" => "support.null-audio-sink",
        "node.name" => name,
        "node.description" => description,
        "media.class" => "Audio/Source/Virtual",
        "audio.position" => "FL,FR",
        "audio.channels" => "2",
        "node.always-process" => "true",
    };
    if lock_quantum {
        props.insert("node.force-quantum", quantum.max(1).to_string());
        props.insert("node.lock-quantum", "true");
    } else {
        props.insert(
            "node.latency",
            format!("{}/{}", quantum.max(1), SAMPLE_RATE),
        );
    }
    let node = core
        .create_object::<pw::node::Node>("adapter", &props)
        .context("no se pudo crear el micrófono virtual (factory adapter)")?;

    let bound = Rc::new(Cell::new(0u32));
    let bound_cb = bound.clone();
    let listener = node
        .upcast_ref()
        .add_listener_local()
        .bound(move |id| bound_cb.set(id))
        .register();

    roundtrip(mainloop, core)?;

    let id = bound.get();
    if id == 0 {
        return Err(anyhow!(
            "el nodo virtual no fue publicado por PipeWire (¿existe la factory adapter?)"
        ));
    }
    debug!("micrófono virtual {} listo con id {}", name, id);
    Ok((Some(node), Some(listener), id))
}

pub fn roundtrip(mainloop: &pw::main_loop::MainLoopRc, core: &pw::core::CoreRc) -> Result<()> {
    let done = Rc::new(Cell::new(false));
    let done_cb = done.clone();
    let ml = mainloop.clone();
    let pending = core.sync(0).context("core.sync falló")?;
    let _listener = core
        .add_listener_local()
        .done(move |id, seq| {
            if id == pw::core::PW_ID_CORE && seq == pending {
                done_cb.set(true);
                ml.quit();
            }
        })
        .register();

    let started = Instant::now();
    let timeout = Duration::from_secs(3);
    while !done.get() {
        if started.elapsed() > timeout {
            anyhow::bail!("tiempo de espera agotado comunicándose con PipeWire (¿está corriendo el servidor?)");
        }
        mainloop.run();
    }
    Ok(())
}

