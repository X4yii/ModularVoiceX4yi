use pipewire as pw;
use pw::properties::properties;
use tracing::{debug, warn};

use crate::engine::server::Engine;

impl Engine {
    pub(crate) fn try_link(&mut self) {
        let Some(virtual_id) = self.virtual_node_id else {
            return;
        };
        let Some(playback) = self.playback.as_ref() else {
            return;
        };
        // `pw_stream_get_node_id` returns PW_ID_ANY for a stream that is not
        // bound yet, so prefer the registry's global node id.
        let playback_id = self
            .nodes
            .borrow()
            .values()
            .find(|n| n.name == "mvx.output")
            .map(|n| n.id)
            .unwrap_or(playback.node_id);
        if playback_id == 0 || playback_id == u32::MAX {
            return;
        }

        let (outs, ins): (Vec<_>, Vec<_>) = {
            let ports = self.ports.borrow();
            let outs = ports
                .values()
                .filter(|p| p.node_id == playback_id && p.direction == "out")
                .cloned()
                .collect::<Vec<_>>();
            let ins = ports
                .values()
                .filter(|p| p.node_id == virtual_id && p.direction == "in")
                .cloned()
                .collect::<Vec<_>>();
            (outs, ins)
        };
        if outs.is_empty() || ins.is_empty() {
            return;
        }

        for out in &outs {
            let candidate = ins
                .iter()
                .find(|p| p.channel.is_some() && p.channel == out.channel)
                .or_else(|| ins.first());
            let Some(input) = candidate else { continue };
            if !self.linked_ports.insert((out.id, input.id)) {
                continue;
            }
            let props = properties! {
                "link.output.node" => out.node_id.to_string(),
                "link.output.port" => out.id.to_string(),
                "link.input.node" => input.node_id.to_string(),
                "link.input.port" => input.id.to_string(),
            };
            match self
                .core
                .create_object::<pw::link::Link>("link-factory", &props)
            {
                Ok(link) => {
                    self.links.push(link);
                    debug!(
                        "linked {}:{} -> {}:{}",
                        out.node_id, out.name, input.node_id, input.name
                    );
                }
                Err(err) => {
                    self.linked_ports.remove(&(out.id, input.id));
                    if !self.link_warned {
                        warn!("no se pudo crear el link de playback: {err}");
                        self.link_warned = true;
                    }
                }
            }
        }
    }
}

