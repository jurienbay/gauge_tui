pub mod d3;
pub mod dihedral;
pub mod su2;
pub mod u1;
pub mod plaquette2d;

use crate::lesson::GoalCondition;
use ratatui::widgets::canvas::Context;

/// State for the `[t]` parallel-transport ghost animation sliding from `from_site` to `from_site + 1`.
#[derive(Clone, Copy)]
pub struct TransportAnim {
    pub from_site: usize,
    /// Normalized interpolation progress in `0.0..=1.0`.
    pub progress: f64,
}

/// Live metadata for the currently highlighted Site or Link shown in the bottom-left inspector.
pub struct InspectorReadout {
    /// Short badge label (e.g., `"Site S2"` or `"Link A1"`).
    pub badge: String,
    /// `true` when inspecting a matter Site (yellow), `false` when inspecting a gauge Link (magenta).
    pub is_site: bool,
    /// Primary value readout (e.g., `"+1.00 rad (57°)"` or `"F90 (Flipped)"`).
    pub primary: String,
    /// Contextual role note (e.g., `"• S1→S2 bridge"`).
    pub secondary: String,
}

/// Mode-agnostic telemetry rendered by the UI (canvas header, tension meters, and holonomy bar).
pub struct ModelTelemetry {
    pub canvas_title: String,
    pub controls_hint: &'static str,
    pub naive_title: &'static str,
    pub show_tension_bars: bool,
    /// Normalized `[0.0, 1.0]` ratio for the red Naive (non-gauge-invariant) meter.
    pub naive_ratio: f64,
    pub naive_label: String,
    pub covariant_title: &'static str,
    /// Normalized `[0.0, 1.0]` ratio for the green Covariant (gauge-invariant) meter.
    pub covariant_ratio: f64,
    pub covariant_label: String,
    /// Summary of the closed-loop Wilson holonomy / physical curvature observable.
    pub holonomy_summary: String,
}

pub struct LiveEquations {
    /// Line 1 shown in Red (Naive / non-covariant calculation at cursor)
    pub naive_line: String,
    /// Line 2 shown in Green (Gauge-covariant calculation at cursor)
    pub covariant_line: String,
}

/// Unified interface implemented by every lattice gauge theory model (`D4`, `U1`, `Su2`, etc.).
/// Keeps `main.rs` and `ui/` completely decoupled from group-specific math.
pub trait GaugeModel {
    /// Number of lattice sites (and links) on the closed ring.
    fn len(&self) -> usize;

    // --- User Interaction Handlers ---

    /// Rotate or increment the currently selected Site (`cursor` even) or Link (`cursor` odd).
    fn adjust_selected(&mut self, cursor: usize, dir: i8) -> String;

    /// Mode-specific secondary action on `[x]` (e.g., tile reflection in `D4` or Pauli axis cycle in `Su2`).
    fn secondary_action(&mut self, cursor: usize) -> Option<String>;

    /// Apply a true local gauge transformation at `site`, updating both adjacent links simultaneously.
    fn local_gauge_transform(&mut self, site: usize) -> String;

    /// Perform axial gauge-fixing across links `A0..A_{N-2}`, concentrating loop holonomy onto `A_{N-1}`.
    fn axial_gauge_fix(&mut self) -> String;

    /// Optional extra keybindings specific to a model (e.g., `[Space]`, `[1]`, `[2]` in `U1`).
    fn on_key(&mut self, _code: char) -> Option<String> {
        None
    }

    /// Advance time-dependent animations (such as wavepacket propagation) by `dt`.
    fn tick(&mut self, _dt: f64) {}

    // --- Curriculum & Rendering Queries ---

    /// Evaluate whether the current field configuration satisfies the active lesson's `GoalCondition`.
    fn check_goal(&self, goal: &GoalCondition) -> bool;

    /// Build the live readout for the element under `cursor`.
    fn inspect(&self, cursor: usize) -> InspectorReadout;

    /// Compute gauge-variant vs. gauge-invariant tension metrics and loop holonomy text.
    fn telemetry(&self) -> ModelTelemetry;

    /// Paint the lattice sites, gauge links, central holonomy core, and optional `[t]` transport ghost.
    fn paint_canvas(&self, ctx: &mut Context, cursor: usize, transport: Option<TransportAnim>);

    /// Total selectable cursor positions (defaults to `2 * len()` for 1D rings).
    fn selectable_count(&self) -> usize {
        self.len() * 2
    }

    /// Map a cursor position to its underlying site index (used by `[g]` and `[t]`).
    fn site_for_cursor(&self, cursor: usize) -> usize {
        cursor / 2
    }

    /// Live symbolic + numeric equations rendered directly below the canvas.
    fn live_equations(&self, cursor: usize) -> LiveEquations;

    /// Multi-line mathematical deep-dive (Cayley table, 2x2 matrices, or algebraic proof) for `[e]`.
    fn math_deep_dive(&self, cursor: usize) -> Vec<String>;
}
