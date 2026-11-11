use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use anyhow::{anyhow, Context as AnyhowContext, Result};
use pipewire as pw;

use mvx_core::{Config, Preset, SharedState};

pub(crate) mod linking;
pub(crate) mod server;
pub(crate) mod streams;
pub(crate) mod types;
pub(crate) mod virtual_source;

#[allow(unused_imports)]
pub(crate) use server::Engine;
#[allow(unused_imports)]
pub(crate) use types::{
    Capture, CaptureData, NodeMeta, Playback, PlaybackData, PortMeta, CHANNELS, RING_CAPACITY,
    SAMPLE_RATE, TICK,
};

#[derive(Clone, Debug)]
pub enum AudioCommand {
    SetInput(String),
    SetGain(f32),
    SetMute(bool),
    ApplyPreset { id: String },
    UpsertPreset { preset: Preset, activate: bool },
    DeletePreset { id: String },
    ResetPreset { id: String },
    EnrollVoice { name: String, seconds: u32 },
    DeleteVoice { name: String },
    SetBypass(bool),
    SetMonitor { enabled: bool, gain_db: f32 },
    StartLoopRecord,
    StopLoopTest,
    TriggerSound { id: String },
    StopSounds,
    ResetConfig(mvx_core::ConfigResetTarget),
    CloneVoiceValidate(String),
    CloneVoiceSave(mvx_core::VoiceCloneSession),
    ReloadAudio,
    Rescan,
    Tick,
    Shutdown,
}

pub type CommandSender = pw::channel::Sender<AudioCommand>;

pub struct AudioEngine {
    inner: Rc<RefCell<Engine>>,
    mainloop: pw::main_loop::MainLoopRc,
    command_rx: Option<pw::channel::Receiver<AudioCommand>>,
    sender: CommandSender,
    tick_stop: Arc<AtomicBool>,
}

impl AudioEngine {
    pub fn new(shared: Arc<SharedState>, config: Config) -> Result<Self> {
        pw::init();
        let mainloop = pw::main_loop::MainLoopRc::new(None)
            .context("no se pudo crear el MainLoop de PipeWire")?;
        let context = pw::context::ContextRc::new(&mainloop, None)
            .context("no se pudo crear el contexto de PipeWire")?;
        let core = context
            .connect_rc(None)
            .context("no se pudo conectar al core de PipeWire")?;
        let registry = core
            .get_registry_rc()
            .context("no se pudo obtener el registry de PipeWire")?;

        let (sender, command_rx) = pw::channel::channel();

        let engine = Engine::new(mainloop.clone(), core, registry, shared, config)?;

        Ok(Self {
            inner: Rc::new(RefCell::new(engine)),
            mainloop,
            command_rx: Some(command_rx),
            sender,
            tick_stop: Arc::new(AtomicBool::new(false)),
        })
    }

    pub fn sender(&self) -> CommandSender {
        self.sender.clone()
    }

    pub fn run(mut self) -> Result<()> {
        let rx = self
            .command_rx
            .take()
            .ok_or_else(|| anyhow!("engine ya iniciado"))?;

        let inner = self.inner.clone();
        let _attached = rx.attach(self.mainloop.loop_(), move |cmd| {
            if let Ok(mut engine) = inner.try_borrow_mut() {
                engine.handle_command(cmd);
            }
        });

        let tick_stop = self.tick_stop.clone();
        let tick_sender = self.sender.clone();
        let ticker = std::thread::Builder::new()
            .name("mvx-tick".into())
            .spawn(move || {
                while !tick_stop.load(Ordering::Relaxed) {
                    std::thread::sleep(TICK);
                    if tick_sender.send(AudioCommand::Tick).is_err() {
                        break;
                    }
                }
            })
            .context("no se pudo crear el hilo de tick")?;

        self.mainloop.run();
        self.tick_stop.store(true, Ordering::Relaxed);
        let _ = ticker.join();
        if let Ok(engine) = self.inner.try_borrow() {
            engine.shared.set_running(false);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rtrb::RingBuffer;

    #[test]
    fn ring_buffer_bridge_zero_underrun_under_steady_state() {
        let (mut producer, mut consumer) = RingBuffer::<f32>::new(RING_CAPACITY);
        let block_size = 256;
        let mut underruns = 0usize;
        let mut drops = 0usize;

        let num_blocks = 100;
        let mut captured_total = 0;
        let mut played_total = 0;

        for block_idx in 0..num_blocks {
            // 1. Capture callback: receives mono samples and writes to ring
            let cap_chunk: Vec<f32> = (0..block_size)
                .map(|i| ((block_idx * block_size + i) as f32).sin())
                .collect();

            let free = producer.slots();
            if free >= cap_chunk.len() {
                for &s in &cap_chunk {
                    let _ = producer.push(s);
                }
                captured_total += cap_chunk.len();
            } else {
                drops += 1;
            }

            // 2. Playback callback: reads from ring
            for _ in 0..block_size {
                match consumer.pop() {
                    Ok(_) => played_total += 1,
                    Err(_) => underruns += 1,
                }
            }
        }

        assert_eq!(drops, 0, "no samples should be dropped in steady state");
        assert_eq!(underruns, 0, "no underruns should occur in steady state");
        assert_eq!(captured_total, played_total);
    }
}
