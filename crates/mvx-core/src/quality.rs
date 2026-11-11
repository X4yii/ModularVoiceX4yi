use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Quality {
    Ultra,
    #[default]
    Balanced,
    High,
}

impl Quality {
    pub fn block_size(self) -> usize {
        match self {
            // The old 512-sample option was too short for clean voice: it
            // produced audible phasiness and warbling. Keep this mode for
            // low-latency monitoring, but give it enough analysis window to
            // stay intelligible.
            Self::Ultra => 1024,
            Self::Balanced => 2048,
            Self::High => 4096,
        }
    }

    pub fn interval(self) -> usize {
        self.block_size() / 4
    }

    pub fn latency_ms(self) -> f32 {
        self.block_size() as f32 * 1000.0 / 48_000.0
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Ultra => "Ultra",
            Self::Balanced => "Equilibrado",
            Self::High => "Alta",
        }
    }

    pub fn from_label(label: &str) -> Self {
        match label.to_lowercase().as_str() {
            "ultra" => Self::Ultra,
            "high" | "alta" | "calidad" => Self::High,
            _ => Self::Balanced,
        }
    }
}

