use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Style};
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::Frame;

use crate::app::App;
use crate::types::{Action, SliderKind};

impl App {
    pub(crate) fn draw_filtros(&mut self, frame: &mut Frame<'_>, area: Rect) {
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(area);

        let Some(preset) = self.selected_or_active().cloned() else {
            return;
        };

        // RACK A: DINAMICA
        let block_a = Block::default()
            .borders(Borders::ALL)
            .title(" Rack A: Dinamica & Limpieza ");
        let inner_a = block_a.inner(cols[0]);
        frame.render_widget(block_a, cols[0]);

        let a_rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(1), // HPF toggle
                Constraint::Length(1), // HPF Cutoff
                Constraint::Length(1), // Gate toggle
                Constraint::Length(1), // Gate threshold
                Constraint::Length(1), // Gate meter
                Constraint::Length(1), // DeepFilterNet3 toggle
                Constraint::Length(1), // DeepFilterNet3 strength
                Constraint::Length(1), // CAM++ toggle
                Constraint::Length(1), // CAM++ threshold
                Constraint::Length(1), // CAM++ actions
                Constraint::Length(1), // EQ toggle
                Constraint::Length(1), // EQ Low
                Constraint::Length(1), // EQ Mid
                Constraint::Length(1), // EQ High
                Constraint::Length(1), // Comp toggle
                Constraint::Length(1), // Comp threshold
                Constraint::Length(1), // Comp ratio
                Constraint::Length(1), // Comp makeup
                Constraint::Min(1),    // Comp meter
            ])
            .split(inner_a);

        // HPF
        let hpf = preset.high_pass();
        self.draw_toggle(
            frame,
            a_rows[0],
            if hpf.is_some() {
                "[x] HPF (Paso Alto)"
            } else {
                "[ ] HPF (Paso Alto)"
            },
            Action::ToggleFilter("high_pass"),
            hpf.is_some(),
        );
        self.draw_slider(
            frame,
            a_rows[1],
            "Corte HPF",
            hpf.unwrap_or(80.0),
            20.0,
            300.0,
            "Hz",
            SliderKind::HpfCutoff,
        );

        // Gate
        let gate = preset.noise_gate();
        self.draw_toggle(
            frame,
            a_rows[2],
            if gate.is_some() {
                "[x] Noise Gate"
            } else {
                "[ ] Noise Gate"
            },
            Action::ToggleFilter("noise_gate"),
            gate.is_some(),
        );
        self.draw_slider(
            frame,
            a_rows[3],
            "Umbral Gate",
            gate.as_ref().map(|g| g.threshold_db).unwrap_or(-45.0),
            -60.0,
            0.0,
            "dB",
            SliderKind::GateThreshold,
        );
        frame.render_widget(
            Paragraph::new(format!(
                "  Atenuacion Gate: -{:.1} dB",
                self.state.gate_reduction_db
            ))
            .style(Style::default().fg(Color::DarkGray)),
            a_rows[4],
        );

        // DeepFilterNet3
        let nr = preset.noise_reduction();
        self.draw_toggle(
            frame,
            a_rows[5],
            if nr.is_some() {
                "[x] DeepFilterNet3"
            } else {
                "[ ] DeepFilterNet3"
            },
            Action::ToggleNoise,
            nr.is_some(),
        );
        self.draw_slider(
            frame,
            a_rows[6],
            "Intensidad DeepFilter",
            nr.unwrap_or(0.5),
            0.0,
            1.0,
            "",
            SliderKind::Noise,
        );

        // CAM++
        let speaker = preset.speaker_lock();
        self.draw_toggle(
            frame,
            a_rows[7],
            if speaker.is_some() {
                "[x] Solo mi voz (CAM++)"
            } else {
                "[ ] Solo mi voz (CAM++)"
            },
            Action::ToggleSpeaker,
            speaker.is_some(),
        );
        self.draw_slider(
            frame,
            a_rows[8],
            "Umbral CAM++",
            speaker.as_ref().map(|l| l.threshold).unwrap_or(0.72),
            0.50,
            0.99,
            "",
            SliderKind::Threshold,
        );
        let spk_cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(50),
                Constraint::Percentage(25),
                Constraint::Percentage(25),
            ])
            .split(a_rows[9]);
        let active_prof = speaker
            .as_ref()
            .map(|l| {
                if l.profile.is_empty() {
                    "(sin perfil)"
                } else {
                    &l.profile
                }
            })
            .unwrap_or("(desactivado)");
        self.draw_button(
            frame,
            spk_cols[0],
            &format!("Perfil: {active_prof}"),
            Action::CycleProfile,
            true,
        );
        self.draw_button(frame, spk_cols[1], "Enrolar", Action::EnrollVoice, true);
        self.draw_button(
            frame,
            spk_cols[2],
            "Borrar",
            Action::DeleteVoice,
            speaker.as_ref().is_some_and(|l| !l.profile.is_empty()),
        );

        // EQ
        let eq = preset.equalizer();
        self.draw_toggle(
            frame,
            a_rows[10],
            if eq.is_some() {
                "[x] EQ 3-Bandas"
            } else {
                "[ ] EQ 3-Bandas"
            },
            Action::ToggleFilter("equalizer"),
            eq.is_some(),
        );
        let (low, mid, high) = eq.unwrap_or((0.0, 0.0, 0.0));
        self.draw_slider(
            frame,
            a_rows[11],
            "Graves (100Hz)",
            low,
            -15.0,
            15.0,
            "dB",
            SliderKind::EqLow,
        );
        self.draw_slider(
            frame,
            a_rows[12],
            "Medios (1kHz)",
            mid,
            -15.0,
            15.0,
            "dB",
            SliderKind::EqMid,
        );
        self.draw_slider(
            frame,
            a_rows[13],
            "Agudos (8kHz)",
            high,
            -15.0,
            15.0,
            "dB",
            SliderKind::EqHigh,
        );

        // Compresor
        let comp = preset.compressor();
        self.draw_toggle(
            frame,
            a_rows[14],
            if comp.is_some() {
                "[x] Compresor"
            } else {
                "[ ] Compresor"
            },
            Action::ToggleFilter("compressor"),
            comp.is_some(),
        );
        self.draw_slider(
            frame,
            a_rows[15],
            "Umbral Comp",
            comp.as_ref().map(|c| c.threshold_db).unwrap_or(-18.0),
            -40.0,
            0.0,
            "dB",
            SliderKind::CompThreshold,
        );
        self.draw_slider(
            frame,
            a_rows[16],
            "Ratio Comp",
            comp.as_ref().map(|c| c.ratio).unwrap_or(3.0),
            1.0,
            10.0,
            ":1",
            SliderKind::CompRatio,
        );
        self.draw_slider(
            frame,
            a_rows[17],
            "Makeup Gain",
            comp.as_ref().map(|c| c.makeup_db).unwrap_or(2.0),
            0.0,
            24.0,
            "dB",
            SliderKind::CompMakeup,
        );
        frame.render_widget(
            Paragraph::new(format!(
                "  Reduccion Comp: -{:.1} dB",
                self.state.comp_reduction_db
            ))
            .style(Style::default().fg(Color::DarkGray)),
            a_rows[18],
        );

        // RACK B: MODULACION & CARACTER
        let block_b = Block::default()
            .borders(Borders::ALL)
            .title(" Rack B: Modulacion & FX ");
        let inner_b = block_b.inner(cols[1]);
        frame.render_widget(block_b, cols[1]);

        let b_rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(1), // Pitch
                Constraint::Length(1), // Formant
                Constraint::Length(1), // Robot toggle
                Constraint::Length(1), // Robot freq
                Constraint::Length(1), // Robot mix
                Constraint::Length(1), // Ring toggle
                Constraint::Length(1), // Ring freq
                Constraint::Length(1), // Ring mix
                Constraint::Length(1), // Dist toggle
                Constraint::Length(1), // Dist drive
                Constraint::Length(1), // Dist mix
                Constraint::Length(1), // Chorus toggle
                Constraint::Length(1), // Chorus mix
                Constraint::Length(1), // Reverb toggle
                Constraint::Length(1), // Reverb room
                Constraint::Min(1),    // Reverb mix
            ])
            .split(inner_b);

        self.draw_slider(
            frame,
            b_rows[0],
            "Pitch (Tono)",
            preset.pitch_semitones,
            -12.0,
            12.0,
            "st",
            SliderKind::Pitch,
        );
        self.draw_slider(
            frame,
            b_rows[1],
            "Formantes (Timbre)",
            preset.formant_semitones,
            -12.0,
            12.0,
            "st",
            SliderKind::Formant,
        );

        // Robot
        let robot = preset.robotizer();
        self.draw_toggle(
            frame,
            b_rows[2],
            if robot.is_some() {
                "[x] Robotizer"
            } else {
                "[ ] Robotizer"
            },
            Action::ToggleFilter("robotizer"),
            robot.is_some(),
        );
        let (rfreq, rmix) = robot.unwrap_or((80.0, 0.5));
        self.draw_slider(
            frame,
            b_rows[3],
            "Freq Robot",
            rfreq,
            20.0,
            500.0,
            "Hz",
            SliderKind::RobotFreq,
        );
        self.draw_slider(
            frame,
            b_rows[4],
            "Mix Robot",
            rmix,
            0.0,
            1.0,
            "",
            SliderKind::RobotMix,
        );

        // Ring
        let ring = preset.ring_mod();
        self.draw_toggle(
            frame,
            b_rows[5],
            if ring.is_some() {
                "[x] Ring Modulator"
            } else {
                "[ ] Ring Modulator"
            },
            Action::ToggleFilter("ring_mod"),
            ring.is_some(),
        );
        let (ring_f, ring_m) = ring.unwrap_or((240.0, 0.5));
        self.draw_slider(
            frame,
            b_rows[6],
            "Carrier Freq",
            ring_f,
            50.0,
            2000.0,
            "Hz",
            SliderKind::RingFreq,
        );
        self.draw_slider(
            frame,
            b_rows[7],
            "Mix Ring",
            ring_m,
            0.0,
            1.0,
            "",
            SliderKind::RingMix,
        );

        // Dist
        let dist = preset.distortion();
        self.draw_toggle(
            frame,
            b_rows[8],
            if dist.is_some() {
                "[x] Distortion"
            } else {
                "[ ] Distortion"
            },
            Action::ToggleFilter("distortion"),
            dist.is_some(),
        );
        self.draw_slider(
            frame,
            b_rows[9],
            "Drive",
            dist.as_ref().map(|d| d.drive).unwrap_or(6.0),
            0.0,
            24.0,
            "dB",
            SliderKind::DistDrive,
        );
        self.draw_slider(
            frame,
            b_rows[10],
            "Mix Dist",
            dist.as_ref().map(|d| d.mix).unwrap_or(0.5),
            0.0,
            1.0,
            "",
            SliderKind::DistMix,
        );

        // Chorus
        let chorus = preset.chorus();
        self.draw_toggle(
            frame,
            b_rows[11],
            if chorus.is_some() {
                "[x] Chorus"
            } else {
                "[ ] Chorus"
            },
            Action::ToggleFilter("chorus"),
            chorus.is_some(),
        );
        self.draw_slider(
            frame,
            b_rows[12],
            "Mix Chorus",
            chorus.as_ref().map(|c| c.mix).unwrap_or(0.4),
            0.0,
            1.0,
            "",
            SliderKind::ChorusMix,
        );

        // Reverb
        let reverb = preset.reverb();
        self.draw_toggle(
            frame,
            b_rows[13],
            if reverb.is_some() {
                "[x] Reverb"
            } else {
                "[ ] Reverb"
            },
            Action::ToggleFilter("reverb"),
            reverb.is_some(),
        );
        self.draw_slider(
            frame,
            b_rows[14],
            "Room Size",
            reverb.as_ref().map(|r| r.room_size).unwrap_or(0.6),
            0.0,
            1.0,
            "",
            SliderKind::ReverbRoom,
        );
        self.draw_slider(
            frame,
            b_rows[15],
            "Mix Reverb",
            reverb.as_ref().map(|r| r.mix).unwrap_or(0.3),
            0.0,
            1.0,
            "",
            SliderKind::ReverbMix,
        );
    }
}

