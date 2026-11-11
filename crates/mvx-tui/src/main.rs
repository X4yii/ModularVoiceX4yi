mod app;
mod cli;
mod daemon;
mod types;
mod ui;
mod widgets;

use std::io;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use mvx_core::clone::CloneStatus;
use mvx_core::socket_path;
use mvx_ipc::{Client, Request};
use ratatui::crossterm::event::{
    DisableFocusChange, DisableMouseCapture, EnableFocusChange, EnableMouseCapture,
};
use ratatui::crossterm::execute;

use app::App;
use cli::{doctor, models_command, ModelsAction};
use daemon::connect_or_start;

#[derive(Debug, Parser)]
#[command(name = "mvx", about = "MVX voice modulator client")]
struct Args {
    #[command(subcommand)]
    command: Option<CliCommand>,
}

#[derive(Debug, Subcommand)]
enum CliCommand {
    /// Abrir la TUI interactiva.
    Tui,
    /// Imprimir snapshot del estado (usar --waybar para modulo Waybar JSON).
    Status {
        /// Formato JSON de una linea para barra de estado Waybar / Polybar.
        #[arg(long)]
        waybar: bool,
    },
    /// Comandos rapidos de control CLI (mute, bypass, monitor, presets, soundboard).
    Ctl {
        #[command(subcommand)]
        action: CtlAction,
    },
    /// Listar dispositivos de entrada fisicos disponibles.
    Devices,
    /// Diagnosticar el daemon y la ruta de audio PipeWire.
    Doctor,
    /// Administrar modelos neuronales (CAM++ y Silero VAD).
    Models {
        #[command(subcommand)]
        action: ModelsAction,
    },
    /// [ALPHA] Clonar una voz desde un archivo de audio (WAV, MP3, OGG, FLAC).
    Clone {
        /// Ruta al archivo de audio de muestra.
        path: PathBuf,
        /// Nombre para el preset de voz clonada.
        #[arg(short, long, default_value = "Voz Clonada")]
        name: String,
        /// Activar el preset inmediatamente en mvxd.
        #[arg(short, long, default_value_t = true)]
        activate: bool,
    },
    /// Solicitar a mvxd que se apague de forma limpia.
    Shutdown,
}

#[derive(Debug, Subcommand)]
enum CtlAction {
    /// Conmutar silenciado del microfono.
    ToggleMute,
    /// Conmutar bypass del DSP (microfono limpio).
    ToggleBypass,
    /// Conmutar Sidetone / retorno en auriculares en tiempo real.
    ToggleMonitor,
    /// Ajustar ganancia del retorno Sidetone (en dB).
    MonitorGain { gain_db: f32 },
    /// Aplicar un preset de voz por su ID.
    Preset { id: String },
    /// Pasar al siguiente preset.
    NextPreset,
    /// Pasar al preset anterior.
    PrevPreset,
    /// Reproducir clip de audio por su ID.
    Sound { id: String },
    /// Detener reproduccion de clips.
    StopSounds,
    /// Controlar el Loop Tester (record, stop, toggle).
    LoopTest {
        #[arg(default_value = "toggle")]
        action: String,
    },
    /// Recargar la ruta de audio PipeWire.
    ReloadAudio,
}

fn main() -> Result<()> {
    let args = Args::parse();
    match args.command.unwrap_or(CliCommand::Tui) {
        CliCommand::Tui => run_tui(),
        CliCommand::Status { waybar } => {
            let mut client = connect_or_start()?;
            let state = client.state()?;
            if waybar {
                let (text, alt, class) = if state.muted {
                    ("[MUTE]".to_string(), "muted", "muted")
                } else if state.bypass {
                    ("[BYPASS]".to_string(), "bypass", "warning")
                } else {
                    (
                        format!("[MVX] {}", state.active_preset_name),
                        "active",
                        "active",
                    )
                };
                let tooltip = format!(
                    "ModularVoiceX4yi\nPreset: {}\nLatencia: {:.1} ms\nSidetone: {}\nBypass: {}",
                    state.active_preset_name,
                    state.total_latency_ms,
                    if state.monitor_enabled { "On" } else { "Off" },
                    if state.bypass { "On" } else { "Off" }
                );
                let json = serde_json::json!({
                    "text": text,
                    "alt": alt,
                    "tooltip": tooltip,
                    "class": class,
                    "percentage": if state.muted { 0 } else { 100 },
                });
                println!("{}", json);
            } else {
                println!("{}", serde_json::to_string_pretty(&state)?);
            }
            Ok(())
        }
        CliCommand::Ctl { action } => {
            let mut client = connect_or_start()?;
            match action {
                CtlAction::ToggleMute => {
                    let state = client.state()?;
                    client.set_mute(!state.muted)?;
                    println!("Mute: {}", if !state.muted { "ON" } else { "OFF" });
                }
                CtlAction::ToggleBypass => {
                    let state = client.state()?;
                    client.set_bypass(!state.bypass)?;
                    println!("Bypass: {}", if !state.bypass { "ON" } else { "OFF" });
                }
                CtlAction::ToggleMonitor => {
                    let state = client.state()?;
                    client.set_monitor(!state.monitor_enabled, state.monitor_gain_db)?;
                    println!(
                        "Sidetone: {}",
                        if !state.monitor_enabled { "ON" } else { "OFF" }
                    );
                }
                CtlAction::MonitorGain { gain_db } => {
                    let state = client.state()?;
                    client.set_monitor(state.monitor_enabled, gain_db)?;
                    println!("Sidetone: {:.1} dB", gain_db);
                }
                CtlAction::Preset { id } => {
                    client.apply_preset(id.clone())?;
                    println!("Preset: {}", id);
                }
                CtlAction::NextPreset => {
                    let state = client.state()?;
                    if !state.presets.is_empty() {
                        let cur_idx = state
                            .presets
                            .iter()
                            .position(|p| p.id == state.active_preset)
                            .unwrap_or(0);
                        let next_idx = (cur_idx + 1) % state.presets.len();
                        let next_id = &state.presets[next_idx].id;
                        client.apply_preset(next_id.clone())?;
                        println!("Preset: {}", state.presets[next_idx].name);
                    }
                }
                CtlAction::PrevPreset => {
                    let state = client.state()?;
                    if !state.presets.is_empty() {
                        let cur_idx = state
                            .presets
                            .iter()
                            .position(|p| p.id == state.active_preset)
                            .unwrap_or(0);
                        let prev_idx = if cur_idx == 0 {
                            state.presets.len() - 1
                        } else {
                            cur_idx - 1
                        };
                        let prev_id = &state.presets[prev_idx].id;
                        client.apply_preset(prev_id.clone())?;
                        println!("Preset: {}", state.presets[prev_idx].name);
                    }
                }
                CtlAction::Sound { id } => {
                    client.trigger_sound(id.clone())?;
                    println!("Sound: {}", id);
                }
                CtlAction::StopSounds => {
                    client.stop_sounds()?;
                    println!("Sonidos detenidos");
                }
                CtlAction::LoopTest { action } => {
                    let state = client.state()?;
                    match action.to_lowercase().as_str() {
                        "record" | "rec" => {
                            client.start_loop_record()?;
                            println!("Loop tester: grabando 8s...");
                        }
                        "stop" => {
                            client.stop_loop_test()?;
                            println!("Loop tester: detenido");
                        }
                        _ => {
                            if state.loop_test_state == "idle" {
                                client.start_loop_record()?;
                                println!("Loop tester: grabando 8s...");
                            } else {
                                client.stop_loop_test()?;
                                println!("Loop tester: detenido");
                            }
                        }
                    }
                }
                CtlAction::ReloadAudio => {
                    let _ = client.request(&Request::ReloadAudio)?;
                    println!("Audio PipeWire recargado.");
                }
            }
            Ok(())
        }
        CliCommand::Devices => {
            let mut client = connect_or_start()?;
            let state = client.state()?;
            if state.devices.is_empty() {
                println!("No hay entradas fisicas visibles.");
            }
            for device in &state.devices {
                let marker = if state.selected_input.as_deref() == Some(device.name.as_str()) {
                    "*"
                } else {
                    " "
                };
                println!("{marker} {:<45} {}", device.name, device.description);
            }
            Ok(())
        }
        CliCommand::Doctor => doctor(),
        CliCommand::Models { action } => models_command(action),
        CliCommand::Clone {
            path,
            name,
            activate,
        } => {
            eprintln!("AVISO: la clonacion de voz esta en etapa ALPHA (muy temprana); la calidad y la estabilidad no estan garantizadas.");
            if !mvx_core::openvoice_models_ready() {
                anyhow::bail!(
                    "faltan los modelos de clonacion (OpenVoice V2). Ejecuta `mvx models install`"
                );
            }
            if !path.is_file() {
                anyhow::bail!("no existe el archivo de muestra: {}", path.display());
            }
            let mut client = connect_or_start()?;
            let path_str = path.to_string_lossy().to_string();
            client.clone_voice_validate(path_str)?;
            // La validacion es asincrona en el motor: esperar a que termine.
            let deadline = Instant::now() + Duration::from_secs(120);
            let state = loop {
                std::thread::sleep(Duration::from_millis(400));
                let state = client.state()?;
                match state.clone_session.status {
                    CloneStatus::Ready => break state,
                    CloneStatus::Error => {
                        anyhow::bail!("clonacion fallida: {}", state.clone_session.status_message)
                    }
                    _ if Instant::now() > deadline => {
                        anyhow::bail!("tiempo de espera agotado analizando la muestra")
                    }
                    _ => {}
                }
            };
            let mut session = state.clone_session;
            session.name = name.clone();
            let preset = session.to_preset();
            let preset_id = preset.id.clone();
            client.upsert_preset(preset, activate)?;
            client.clone_voice_save(session.clone())?;
            println!("Muestra cargada: {}", session.source_path.display());
            println!("Duracion: {:.2} s", session.duration_secs);
            println!("Pitch estimado: {:+.1} st", session.pitch_offset);
            println!("Formantes estimados: {:+.1} st", session.formant_offset);
            println!("Modelo neuronal: {}", session.model_target);
            println!(
                "Perfil clonado guardado como preset: «{}» (ID: {})",
                name, preset_id
            );
            if activate {
                println!("Preset activado en vivo en mvxd.");
            }
            Ok(())
        }
        CliCommand::Shutdown => {
            let mut client =
                Client::connect(&socket_path()).context("no se pudo conectar al daemon")?;
            let _ = client.request(&Request::Shutdown)?;
            println!("mvxd: detenido");
            Ok(())
        }
    }
}

fn run_tui() -> Result<()> {
    let mut app = App::new();
    let mut terminal = ratatui::init();
    match enable_mouse_capture() {
        Ok(()) => {
            app.mouse_active = true;
            app.status = "Raton activo (clic / arrastre / rueda)".into();
        }
        Err(err) => {
            app.mouse_active = false;
            app.status = format!("Raton no disponible ({err}); navegacion por teclado");
        }
    }
    let result = app.run(&mut terminal);
    disable_mouse_capture();
    ratatui::restore();
    result
}

pub(crate) fn enable_mouse_capture() -> io::Result<()> {
    execute!(io::stdout(), EnableMouseCapture, EnableFocusChange)
}

pub(crate) fn disable_mouse_capture() {
    let _ = execute!(io::stdout(), DisableFocusChange, DisableMouseCapture);
}
