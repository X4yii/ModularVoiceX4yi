use ratatui::style::{Color, Modifier, Style};

pub fn key_style() -> Style {
    Style::default()
        .fg(Color::Black)
        .bg(Color::Gray)
        .add_modifier(Modifier::BOLD)
}

pub fn db_to_ratio(db: f32) -> f64 {
    (((db + 60.0) / 60.0).clamp(0.0, 1.0)) as f64
}

pub fn spark_bar(db: f32) -> &'static str {
    if db < -55.0 {
        " "
    } else if db < -45.0 {
        "_"
    } else if db < -35.0 {
        "."
    } else if db < -25.0 {
        "-"
    } else if db < -18.0 {
        "="
    } else if db < -12.0 {
        "+"
    } else if db < -6.0 {
        "*"
    } else {
        "#"
    }
}

