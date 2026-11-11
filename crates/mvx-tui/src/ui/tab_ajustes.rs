use mvx_core::{socket_path, ConfigResetTarget};
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Style},
    text::Line,
    widgets::{Block, Borders, Paragraph},
    Frame,
};

use crate::app::App;
use crate::types::Action;

impl App {
    pub(crate) fn draw_ajustes(&mut self, frame: &mut Frame<'_>, area: Rect) {
        let block = Block::default()
            .borders(Borders::ALL)
            .title(" Ajustes y Restablecimiento ");
        let inner = block.inner(area);
        frame.render_widget(block, area);

        let rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(4), // Rutas
                Constraint::Length(2), // Reset Global
                Constraint::Length(2), // Resets Especificos
                Constraint::Length(2), // Modelos
                Constraint::Min(1),    // Salir
            ])
            .split(inner);

        frame.render_widget(
            Paragraph::new(vec![
                Line::from(format!("Config:   {}", mvx_core::config_path().display())),
                Line::from(format!("Presets:  {}", mvx_core::presets_path().display())),
                Line::from(format!("Modelos:  {}", mvx_core::models_dir().display())),
                Line::from(format!("Socket:   {}", socket_path().display())),
            ])
            .style(Style::default().fg(Color::DarkGray)),
            rows[0],
        );

        self.draw_button(
            frame,
            rows[1],
            "Restablecer Configuracion Completa de Fabrica",
            Action::OpenResetConfirm(ConfigResetTarget::All),
            true,
        );

        let reset_cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(33),
                Constraint::Percentage(34),
                Constraint::Percentage(33),
            ])
            .split(rows[2]);

        self.draw_button(
            frame,
            reset_cols[0],
            "Reset Audio",
            Action::OpenResetConfirm(ConfigResetTarget::Audio),
            true,
        );
        self.draw_button(
            frame,
            reset_cols[1],
            "Reset Presets",
            Action::OpenResetConfirm(ConfigResetTarget::Presets),
            true,
        );
        self.draw_button(
            frame,
            reset_cols[2],
            "Reset DSP",
            Action::OpenResetConfirm(ConfigResetTarget::Dsp),
            true,
        );

        let models_label = if self.state.models_installed {
            "Modelos Instalados (CAM++ & Silero VAD)"
        } else {
            "Descargar Modelos Neuronales (~30 MB)"
        };
        self.draw_button(frame, rows[3], models_label, Action::InstallModels, true);
    }
}

