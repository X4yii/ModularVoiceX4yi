use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Gauge, Paragraph},
    Frame,
};

use crate::app::App;
use crate::types::Action;
use crate::widgets::{db_to_ratio, spark_bar};

impl App {
    pub(crate) fn draw_dispositivos(&mut self, frame: &mut Frame<'_>, area: Rect) {
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(45), Constraint::Percentage(55)])
            .split(area);

        // Microfonos
        let block_left = Block::default()
            .borders(Borders::ALL)
            .title(" Entradas Fisicas ");
        let inner_left = block_left.inner(cols[0]);
        frame.render_widget(block_left, cols[0]);

        if inner_left.height >= 4 {
            let left_layout = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Min(3), Constraint::Length(1)])
                .split(inner_left);

            let capacity = left_layout[0].height as usize;
            let start = self
                .selected_device
                .saturating_sub(capacity.saturating_sub(1));
            let devices = self.state.devices.clone();

            for (row, (index, device)) in devices
                .iter()
                .enumerate()
                .skip(start)
                .take(capacity)
                .enumerate()
            {
                let rect = Rect::new(
                    left_layout[0].x,
                    left_layout[0].y + row as u16,
                    left_layout[0].width,
                    1,
                );
                let selected = self.state.selected_input.as_deref() == Some(device.name.as_str());
                let highlighted = index == self.selected_device;

                let marker = if selected { "*" } else { " " };
                let style = if highlighted {
                    Style::default()
                        .fg(Color::Black)
                        .bg(Color::Cyan)
                        .add_modifier(Modifier::BOLD)
                } else if selected {
                    Style::default().fg(Color::Cyan)
                } else {
                    Style::default()
                };

                frame.render_widget(
                    Paragraph::new(Line::from(vec![
                        Span::raw(format!("{marker} ")),
                        Span::styled(device.description.clone(), style),
                    ])),
                    rect,
                );
                self.register(rect, Action::SelectDevice(index));
            }

            let btn_cols = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
                .split(left_layout[1]);

            self.draw_button(frame, btn_cols[0], "Actualizar lista", Action::Rescan, true);
            self.draw_button(
                frame,
                btn_cols[1],
                "Recargar audio",
                Action::ReloadAudio,
                true,
            );
        }

        // Telemetria y Loop Tester
        let block_right = Block::default()
            .borders(Borders::ALL)
            .title(" PipeWire Audio ");
        let inner_right = block_right.inner(cols[1]);
        frame.render_widget(block_right, cols[1]);

        let right_rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(2), // VU Meters
                Constraint::Length(1), // Spectrum
                Constraint::Length(2), // Loop tester
                Constraint::Min(3),    // Stats
            ])
            .split(inner_right);

        // Vumetros
        let meter_cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(right_rows[0]);

        let in_ratio = db_to_ratio(self.state.input_peak_db);
        let out_ratio = db_to_ratio(self.state.output_peak_db);

        frame.render_widget(
            Gauge::default()
                .gauge_style(Style::default().fg(if self.state.input_peak_db > -3.0 {
                    Color::Red
                } else {
                    Color::Green
                }))
                .ratio(in_ratio)
                .label(format!("In Peak: {:.1} dB", self.state.input_peak_db)),
            meter_cols[0],
        );

        frame.render_widget(
            Gauge::default()
                .gauge_style(Style::default().fg(if self.state.output_peak_db > -3.0 {
                    Color::Red
                } else {
                    Color::Cyan
                }))
                .ratio(out_ratio)
                .label(format!("Out Peak: {:.1} dB", self.state.output_peak_db)),
            meter_cols[1],
        );

        // Espectro 8 bandas
        let mut spectrum_spans = vec![Span::styled(
            "Espectro: ",
            Style::default().fg(Color::DarkGray),
        )];
        let band_labels = ["60", "150", "400", "1k", "2.5k", "5k", "8k", "14k"];
        for (i, label) in band_labels.iter().enumerate() {
            let db = self.state.spectrum_db.get(i).copied().unwrap_or(-60.0);
            let bar = spark_bar(db);
            let bar_color = if db > -6.0 {
                Color::Red
            } else if db > -18.0 {
                Color::Yellow
            } else if db > -35.0 {
                Color::Cyan
            } else {
                Color::DarkGray
            };
            spectrum_spans.push(Span::raw(format!("{label}:")));
            spectrum_spans.push(Span::styled(
                format!("{bar} "),
                Style::default().fg(bar_color).add_modifier(Modifier::BOLD),
            ));
        }
        frame.render_widget(Paragraph::new(Line::from(spectrum_spans)), right_rows[1]);

        // Loop Tester
        let loop_cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(55), Constraint::Percentage(45)])
            .split(right_rows[2]);

        let (loop_text, loop_color) = match self.state.loop_test_state.as_str() {
            "recording" => ("[REC 8s...]", Color::Red),
            "looping" => ("[PLAY LOOP]", Color::Green),
            _ => ("[LOOP IDLE]", Color::Gray),
        };
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                loop_text,
                Style::default().fg(loop_color).add_modifier(Modifier::BOLD),
            ))),
            loop_cols[0],
        );

        let btn_label = if self.state.loop_test_state == "idle" {
            "Grabar bucle (l)"
        } else {
            "Detener bucle (l)"
        };
        self.draw_button(
            frame,
            loop_cols[1],
            btn_label,
            Action::ToggleLoopRecord,
            true,
        );

        // Stats
        let input_desc = self
            .state
            .selected_input_description
            .clone()
            .or_else(|| self.state.selected_input.clone())
            .unwrap_or_else(|| "(ninguna)".into());

        frame.render_widget(
            Paragraph::new(vec![
                Line::from(vec![
                    Span::styled("Entrada hardware: ", Style::default().fg(Color::Cyan)),
                    Span::raw(input_desc),
                ]),
                Line::from(vec![
                    Span::styled("Salida virtual:   ", Style::default().fg(Color::Green)),
                    Span::raw(format!(
                        "{} (Audio/Source/Virtual para Discord/OBS/Meet)",
                        self.state.virtual_source
                    )),
                ]),
                Line::from(format!(
                    "PipeWire: {} Hz | {} ch | Quantum: {} frames | Xruns: {}",
                    self.state.sample_rate,
                    self.state.channels,
                    self.state.quantum,
                    self.state.xruns
                )),
            ])
            .style(Style::default().fg(Color::Gray)),
            right_rows[3],
        );
    }
}

