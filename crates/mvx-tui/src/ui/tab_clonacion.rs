use mvx_core::CloneStatus;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
    Frame,
};

use crate::app::App;
use crate::types::{Action, SliderKind};

impl App {
    pub(crate) fn draw_clonacion(&mut self, frame: &mut Frame<'_>, area: Rect) {
        let block = Block::default()
            .borders(Borders::ALL)
            .title(" Clonacion de Voz [ALPHA - etapa muy temprana] ");
        let inner = block.inner(area);
        frame.render_widget(block, area);

        let rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(2), // Muestra
                Constraint::Length(2), // Estado
                Constraint::Length(5), // Sliders
                Constraint::Length(2), // Acciones
                Constraint::Min(1),    // Info
            ])
            .split(inner);

        // Muestra
        let p1_cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(50),
                Constraint::Percentage(25),
                Constraint::Percentage(25),
            ])
            .split(rows[0]);

        let path_text = if self.clone_session.source_path.as_os_str().is_empty() {
            "(sin audio cargado)".to_string()
        } else {
            self.clone_session
                .source_path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string()
        };

        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled("Muestra: ", Style::default().fg(Color::Cyan)),
                Span::raw(path_text),
            ])),
            p1_cols[0],
        );

        self.draw_button(
            frame,
            p1_cols[1],
            "Cargar archivo",
            Action::OpenCloneFileInput,
            true,
        );

        self.draw_button(
            frame,
            p1_cols[2],
            "Grabar muestra",
            Action::StartCloneRecording,
            true,
        );

        // Estado
        let (status_badge, status_color) = match self.clone_session.status {
            CloneStatus::Idle => ("[EN ESPERA]", Color::DarkGray),
            CloneStatus::Validating => ("[VALIDANDO]", Color::Yellow),
            CloneStatus::Extracting => ("[EXTRAYENDO EMBEDDINGS]", Color::Yellow),
            CloneStatus::Ready => ("[LISTO]", Color::Green),
            CloneStatus::Synthesizing => ("[SINTETIZANDO]", Color::Cyan),
            CloneStatus::Error => ("[ERROR]", Color::Red),
        };

        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled("Estado IA: ", Style::default().fg(Color::Cyan)),
                Span::styled(
                    status_badge,
                    Style::default()
                        .fg(status_color)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::raw(format!("  ({})", self.clone_session.status_message)),
            ])),
            rows[1],
        );

        // Calibracion
        let p3_rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(1),
                Constraint::Length(1),
                Constraint::Length(1),
                Constraint::Length(1),
                Constraint::Min(1),
            ])
            .split(rows[2]);

        self.draw_slider(
            frame,
            p3_rows[0],
            "Target Pitch",
            self.clone_session.pitch_offset,
            -12.0,
            12.0,
            "st",
            SliderKind::ClonePitch,
        );
        self.draw_slider(
            frame,
            p3_rows[1],
            "Formant Shift",
            self.clone_session.formant_offset,
            -12.0,
            12.0,
            "st",
            SliderKind::CloneFormant,
        );
        self.draw_slider(
            frame,
            p3_rows[2],
            "Blend Similitud",
            self.clone_session.similarity_blend,
            0.0,
            1.0,
            "",
            SliderKind::CloneBlend,
        );
        self.draw_slider(
            frame,
            p3_rows[3],
            "Supresion Ruido",
            self.clone_session.denoise_strength,
            0.0,
            1.0,
            "",
            SliderKind::CloneDenoise,
        );

        // Acciones
        let p4_cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(33),
                Constraint::Percentage(34),
                Constraint::Percentage(33),
            ])
            .split(rows[3]);

        self.draw_button(
            frame,
            p4_cols[0],
            "Probar bucle",
            Action::TestCloneVoice,
            true,
        );
        self.draw_button(
            frame,
            p4_cols[1],
            "Guardar perfil",
            Action::OpenCloneSaveModal,
            true,
        );
        self.draw_button(
            frame,
            p4_cols[2],
            "Descartar",
            Action::DiscardCloneSession,
            true,
        );
    }
}

