use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::Frame;

use mvx_core::Quality;

use crate::app::App;
use crate::types::{Action, SliderKind};

impl App {
    pub(crate) fn draw_perfiles(&mut self, frame: &mut Frame<'_>, area: Rect) {
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(40), Constraint::Percentage(60)])
            .split(area);

        // Columna izquierda: Lista de perfiles
        let block_left = Block::default().borders(Borders::ALL).title(" Perfiles ");
        let inner_left = block_left.inner(cols[0]);
        frame.render_widget(block_left, cols[0]);

        if inner_left.height >= 4 {
            let left_layout = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Min(3), Constraint::Length(1)])
                .split(inner_left);

            let presets = self.state.presets.clone();
            let capacity = left_layout[0].height as usize;
            let selected_index = presets
                .iter()
                .position(|p| p.id == self.selected_preset)
                .unwrap_or(0);
            let start = selected_index.saturating_sub(capacity.saturating_sub(1));

            for (row, preset) in presets.iter().skip(start).take(capacity).enumerate() {
                let y = left_layout[0].y + row as u16;
                let rect = Rect::new(left_layout[0].x, y, left_layout[0].width, 1);
                let selected = preset.id == self.selected_preset;
                let active = preset.id == self.state.active_preset;

                let marker = if active { "*" } else { " " };
                let tag = if preset.builtin {
                    Span::styled("[SYS]", Style::default().fg(Color::DarkGray))
                } else {
                    Span::styled("[USR]", Style::default().fg(Color::Magenta))
                };

                let style = if selected {
                    Style::default()
                        .fg(Color::Black)
                        .bg(Color::Cyan)
                        .add_modifier(Modifier::BOLD)
                } else if active {
                    Style::default().fg(Color::Cyan)
                } else {
                    Style::default()
                };

                frame.render_widget(
                    Paragraph::new(Line::from(vec![
                        Span::raw(format!("{marker} ")),
                        Span::styled(format!("{:<22} ", preset.name), style),
                        tag,
                    ])),
                    rect,
                );
                self.register(rect, Action::SelectPreset(preset.id.clone()));
            }

            // Barra inferior de botones
            let action_cols = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([
                    Constraint::Percentage(25),
                    Constraint::Percentage(25),
                    Constraint::Percentage(25),
                    Constraint::Percentage(25),
                ])
                .split(left_layout[1]);

            let is_builtin = self.selected().map(|p| p.builtin).unwrap_or(false);

            self.draw_button(frame, action_cols[0], "[+] Nuevo", Action::NewPreset, true);
            self.draw_button(frame, action_cols[1], "Activar", Action::ApplyPreset, true);
            self.draw_button(
                frame,
                action_cols[2],
                "Restaurar",
                Action::ResetPreset,
                is_builtin,
            );
            self.draw_button(
                frame,
                action_cols[3],
                "Borrar",
                Action::DeletePreset,
                !is_builtin,
            );
        }

        // Columna derecha: Detalle del perfil
        let block_right = Block::default().borders(Borders::ALL).title(" Parametros ");
        let inner_right = block_right.inner(cols[1]);
        frame.render_widget(block_right, cols[1]);

        let Some(preset) = self.selected_or_active().cloned() else {
            return;
        };

        let right_rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(1), // Nombre
                Constraint::Length(1), // Calidad
                Constraint::Length(1), // Pitch
                Constraint::Length(1), // Formant
                Constraint::Length(1), // Gain
                Constraint::Min(2),    // Cadena de filtros
            ])
            .split(inner_right);

        let active_tag = if preset.id == self.state.active_preset {
            "[ACTIVO EN PIPEWIRE]"
        } else {
            "[SELECCIONADO]"
        };

        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    &preset.name,
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::raw("  "),
                Span::styled(active_tag, Style::default().fg(Color::Yellow)),
            ])),
            right_rows[0],
        );

        // Calidad
        let q_cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(33),
                Constraint::Percentage(34),
                Constraint::Percentage(33),
            ])
            .split(right_rows[1]);

        for (idx, quality) in [Quality::Ultra, Quality::Balanced, Quality::High]
            .into_iter()
            .enumerate()
        {
            let label = format!("{:.0}ms ({})", quality.latency_ms(), quality.label());
            let selected = preset.quality == quality;
            let style = if selected {
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Cyan)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::Gray)
            };
            frame.render_widget(
                Paragraph::new(Line::from(Span::styled(label, style))).alignment(Alignment::Center),
                q_cols[idx],
            );
            self.register(q_cols[idx], Action::Quality(quality));
        }

        // Sliders
        self.draw_slider(
            frame,
            right_rows[2],
            "Pitch",
            preset.pitch_semitones,
            -12.0,
            12.0,
            "st",
            SliderKind::Pitch,
        );
        self.draw_slider(
            frame,
            right_rows[3],
            "Formantes",
            preset.formant_semitones,
            -12.0,
            12.0,
            "st",
            SliderKind::Formant,
        );
        self.draw_slider(
            frame,
            right_rows[4],
            "Ganancia",
            preset.gain_db(),
            -24.0,
            24.0,
            "dB",
            SliderKind::PresetGain,
        );

        // Filtros en cadena
        let mut active_badges = Vec::new();
        active_badges.push(Span::styled(
            "Filtros: ",
            Style::default().fg(Color::DarkGray),
        ));
        for filter in &preset.filters {
            let (tag, color) = if filter.enabled() {
                (format!("[{}] ", filter.kind()), Color::Green)
            } else {
                (format!("-{} ", filter.kind()), Color::DarkGray)
            };
            active_badges.push(Span::styled(tag, Style::default().fg(color)));
        }
        frame.render_widget(Paragraph::new(Line::from(active_badges)), right_rows[5]);
    }
}

