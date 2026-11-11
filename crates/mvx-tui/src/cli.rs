use std::process::{Command, Stdio};

use anyhow::Result;

use mvx_core::socket_path;
use mvx_ipc::{Client, Request, Response};

use crate::daemon::{connect_or_start, have_command};

#[derive(Debug, clap::Subcommand)]
pub enum ModelsAction {
    /// Descargar modelos (CAM++, Silero VAD y OpenVoice V2 [ALPHA]).
    Install,
    /// Imprimir rutas y estado de verificacion de modelos.
    Status,
}

pub fn models_command(action: ModelsAction) -> Result<()> {
    match action {
        ModelsAction::Install => {
            let mut client = connect_or_start()?;
            match client.request(&Request::InstallModels)? {
                Response::Error { message } => println!("Error: {message}"),
                _ => println!("Descarga iniciada en {}", mvx_core::models_dir().display()),
            }
            Ok(())
        }
        ModelsAction::Status => {
            let speaker = mvx_core::speaker_model_path();
            let vad = mvx_core::vad_model_path();
            println!(
                "[{}] speaker: {}",
                if speaker.exists() { "OK" } else { "!!" },
                speaker.display()
            );
            println!(
                "[{}] VAD:     {}",
                if vad.exists() { "OK" } else { "!!" },
                vad.display()
            );
            let ov = mvx_core::openvoice_dir();
            println!(
                "[{}] OpenVoice V2 (clonacion, ALPHA): {}",
                if mvx_core::openvoice_models_ready() {
                    "OK"
                } else {
                    "!!"
                },
                ov.display()
            );
            println!("Perfiles: {}", mvx_core::list_voice_profiles().join(", "));
            Ok(())
        }
    }
}

pub fn doctor_environment() {
    let mark = |ok: bool| if ok { "OK" } else { "!!" };
    println!(
        "  [{}] XDG_RUNTIME_DIR: {}",
        mark(std::env::var_os("XDG_RUNTIME_DIR").is_some()),
        std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "no definido (se usa /tmp)".into())
    );
    let pw = have_command("pw-cli")
        && Command::new("pw-cli")
            .arg("info")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
    println!(
        "  [{}] PipeWire: {}",
        mark(pw),
        if pw {
            "activo"
        } else {
            "no responde (requerido: PipeWire + WirePlumber)"
        }
    );
    println!(
        "  [{}] ffmpeg: {}",
        mark(have_command("ffmpeg")),
        if have_command("ffmpeg") {
            "disponible"
        } else {
            "falta (necesario para clonar desde MP3/OGG/FLAC)"
        }
    );
    println!(
        "  [{}] curl/wget: {}",
        mark(have_command("curl") || have_command("wget")),
        if have_command("curl") || have_command("wget") {
            "disponible"
        } else {
            "falta (necesario para `models install`)"
        }
    );
    println!(
        "  [{}] modelos base (CAM++/Silero): {}",
        mark(mvx_core::speaker_model_path().is_file() && mvx_core::vad_model_path().is_file()),
        if mvx_core::speaker_model_path().is_file() && mvx_core::vad_model_path().is_file() {
            "instalados"
        } else {
            "faltan (`mvx models install`)"
        }
    );
    println!(
        "  [{}] clonacion de voz (ALPHA): {}",
        if mvx_core::openvoice_models_ready() {
            "OK"
        } else {
            "--"
        },
        if mvx_core::openvoice_models_ready() {
            "modelos OpenVoice V2 instalados"
        } else {
            "opcional; modelos no instalados"
        }
    );
    #[cfg(target_arch = "x86_64")]
    println!(
        "  [{}] CPU AVX2: {}",
        mark(std::is_x86_feature_detected!("avx2")),
        if std::is_x86_feature_detected!("avx2") {
            "si"
        } else {
            "no (el rendimiento neuronal sera bajo)"
        }
    );
}

pub fn doctor() -> Result<()> {
    let path = socket_path();
    println!("MVX doctor");
    println!("  socket: {}", path.display());
    println!("  config: {}", mvx_core::config_path().display());
    println!("  presets: {}", mvx_core::presets_path().display());
    println!("  modelos: {}", mvx_core::models_dir().display());
    doctor_environment();
    match Client::connect(&path) {
        Ok(mut client) => {
            println!("  [OK] daemon conectado");
            let state = client.state()?;
            println!(
                "  [{}] motor: {}",
                if state.running { "OK" } else { "!!" },
                if state.running { "running" } else { "stopped" }
            );
            println!("  [OK] fuente virtual: {}", state.virtual_source);
            println!(
                "  [{}] entrada: {}",
                if state.selected_input.is_some() {
                    "OK"
                } else {
                    "!!"
                },
                state
                    .selected_input_description
                    .clone()
                    .or(state.selected_input.clone())
                    .unwrap_or_else(|| "(ninguna)".into())
            );
            println!(
                "  [OK] formato: {} Hz / {} ch",
                state.sample_rate, state.channels
            );
            println!(
                "  [OK] quantum: {} | base {:.2} ms | DSP {:.2} ms | total {:.2} ms",
                state.quantum, state.latency_ms, state.dsp_latency_ms, state.total_latency_ms
            );
            println!(
                "  [OK] preset: {} ({})",
                state.active_preset_name, state.active_preset
            );
            let models_ok =
                mvx_core::speaker_model_path().is_file() && mvx_core::vad_model_path().is_file();
            println!(
                "  [{}] modelos de voz: {}",
                if models_ok { "OK" } else { "!!" },
                if models_ok {
                    "instalados"
                } else {
                    "faltan (ejecuta `mvx models install`)"
                }
            );
            println!(
                "  [{}] perfiles de voz: {}",
                if state.voice_profiles.is_empty() {
                    "--"
                } else {
                    "OK"
                },
                if state.voice_profiles.is_empty() {
                    "sin perfiles (opcional)".to_string()
                } else {
                    state.voice_profiles.join(", ")
                }
            );
            println!(
                "  [{}] xruns: {} | underruns: {} | overflows: {}",
                if state.xruns == 0 { "OK" } else { "!!" },
                state.xruns,
                state.underruns,
                state.overflows
            );
            if let Some(err) = state.error {
                println!("  [!!] error: {err}");
            }
            Ok(())
        }
        Err(err) => {
            println!("  [!!] daemon no disponible: {err}");
            println!("       inicia `mvxd` o `systemctl --user start mvxd`");
            Ok(())
        }
    }
}

