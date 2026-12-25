use ratatui::style::Color;

#[derive(Clone, Copy)]
pub enum NodeShape {
    /// Equilateral triangle with vertex numbers `[Top, BL, BR]` and flip state.
    Triangle { vertices: [u8; 3], flipped: bool },
    /// Unit circle with vector arrow `(vx, vy)` in `[-1, 1]^2` and optional probability halo.
    Vector { vx: f64, vy: f64, halo: f64 },
}

pub struct SceneNode {
    /// Normalized canvas coordinates in `[-100.0, 100.0]`.
    pub x: f64,
    pub y: f64,
    pub label: String,
    pub selected: bool,
    pub highlighted: bool,
    pub shape: NodeShape,
}

pub struct SceneEdge {
    pub from: (f64, f64),
    pub to: (f64, f64),
    pub label: String,
    pub selected: bool,
    pub highlighted: bool,
    /// Optional dial angle shown at edge midpoint.
    pub dial_angle: Option<f64>,
}

pub struct ScenePlaquette {
    pub x: f64,
    pub y: f64,
    pub label: String,
    pub curl: f64,
}

pub struct SceneGhost {
    pub x: f64,
    pub y: f64,
    pub shape: NodeShape,
    /// Optional arrival verdict (`("MATCH!", Color::LightGreen)` or `("CLASH!", Color::LightRed)`).
    pub verdict: Option<(&'static str, Color, (f64, f64))>,
}

pub struct Scene {
    pub title: String,
    pub controls_hint: &'static str,
    pub narration: String,
    pub narration_active: bool,
    pub nodes: Vec<SceneNode>,
    pub edges: Vec<SceneEdge>,
    pub plaquettes: Vec<ScenePlaquette>,
    pub ghost: Option<SceneGhost>,
    pub naive_eq: String,
    pub covariant_eq: String,
    pub show_tension_bars: bool,
    pub naive_ratio: f64,
    pub naive_label: String,
    pub covariant_ratio: f64,
    pub covariant_label: String,
    pub holonomy_line: String,
    pub inspector_badge: String,
    pub inspector_is_site: bool,
    pub inspector_primary: String,
    pub inspector_secondary: String,
    /// Live numerical verification lines appended below the YAML `proof:` derivation in `[e]`.
    pub proof_lines: Vec<String>,
}

/// Helper: standard clockwise ring coordinates starting at 12 o'clock.
pub fn ring_xy(i: usize, n: usize, radius: f64) -> (f64, f64) {
    let theta = std::f64::consts::FRAC_PI_2 - (std::f64::consts::TAU * (i as f64) / (n as f64));
    (radius * theta.cos(), radius * theta.sin())
}
