use crate::physics::{d3::D3Model, grid2d::Grid2DModel, su2::Su2Model, u1::U1Model, PhysicsModel};
use serde::Deserialize;
use std::fs;
use std::path::Path;

/// A thematic curriculum pack sharing a single symmetry group (`D3`, `U1`, `Su2`, or `Plaquette2d`).
#[derive(Deserialize, Clone)]
pub struct LessonPack {
    pub title: String,
    pub steps: Vec<LessonStep>,
    #[serde(default)]
    pub mode: LatticeMode,
}

/// A single guided experiment with formal mathematical blocks, initial field configuration, and goal condition.
#[derive(Deserialize, Clone)]
pub struct LessonStep {
    pub id: String,
    pub title: String,
    /// Block 1: Formal definition of the mathematical objects and state space.
    #[serde(default)]
    pub object: String,
    /// Block 2: Exact group action or gauge transformation law.
    #[serde(default)]
    pub law: String,
    /// Block 3: Gauge-invariant observable or curvature theorem.
    #[serde(default)]
    pub invariant: String,
    /// Step-specific mathematical derivation, axioms, or reference table shown in `[e]`.
    #[serde(default)]
    pub proof: String,
    #[serde(default)]
    pub analogy: String,
    #[serde(default)]
    pub concept: String,
    /// Block 4: Actionable verification task for the learner.
    pub task: String,
    pub initial_sites: Vec<f64>,
    pub initial_links: Vec<f64>,
    pub goal: GoalCondition,
}

/// Declarative goal conditions evaluated live against the active `PhysicsModel`.
#[derive(Deserialize, Clone)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum GoalCondition {
    // --- U(1) Abelian Phase Ring Goals ---
    /// Complete when naive kinetic tension rises above threshold `min`.
    NaiveTensionAbove { min: f64 },
    /// Complete when gauge-covariant tension drops at or below `max`.
    CovariantTensionBelow { max: f64 },
    /// Complete when naive tension diverges from covariant tension by at least `min_diff`.
    NaiveBreaksCovariant { min_diff: f64 },
    /// Complete when links A0..A_{N-2} are gauge-fixed near zero while closed-loop flux >= `min_flux`.
    FluxTrappedInLastLink { min_flux: f64 },
    /// Complete when enclosed flux approaches Φ = π and suppresses detector S3 intensity <= `max_detector`.
    DestructiveInterference { max_detector: f64 },

    // --- D3 Triangle Group Goals ---
    /// Complete when `site` matches the encoded D3 group element `code` (`0..=5`).
    D3SiteEquals { site: usize, code: u8 },
    /// Complete when S0 and S1 are both flipped and in distinct orientations (`r·s != s·r`).
    D3PairDistinct,
    /// Complete when naive vertex clashes across neighbors reach at least `min`.
    D3NaiveMismatchAbove { min: usize },
    /// Complete when covariant clashes stay at 0 while naive clashes reach at least `min_naive`.
    D3CovariantZeroWithNaiveAbove { min_naive: usize },
    /// Complete when links A0..A_{N-2} equal R0 while closed-loop holonomy W != R0.
    D3HolonomyNonTrivial,

    // --- SU(2) Non-Abelian Spinor Goals ---
    /// Complete when naive spinor tension diverges from SU(2)-covariant tension by at least `min_diff`.
    Su2NaiveBreaksCovariant { min_diff: f64 },
    /// Complete when SU(2)-covariant spinor tension drops at or below `max`.
    Su2CovariantBelow { max: f64 },
    /// Complete when gauge-invariant Wilson loop trace `(1/2)Tr(W)` drops at or below `max_half_trace`.
    Su2WilsonTraceBelow { max_half_trace: f64 },

    // --- 2D Plaquette Grid Goals ---
    /// Complete when all 4 plaquette curls F_xy are ~0 while naive tension >= `min_naive` (2D pure gauge).
    PlaquetteCurlZeroWithNaiveAbove { min_naive: f64 },
    /// Complete when `target_plaquette` encloses `|F_xy| >= min_flux` while all other plaquettes have `F_xy ~ 0`.
    PlaquetteFluxLocalized {
        target_plaquette: usize,
        min_flux: f64,
    },
    /// Complete when the 8 spanning-tree links (H0, H1, V0..V5) are gauge-fixed near 0.
    PlaquetteGaugeFixed,

    // --- Shared ---
    /// Always satisfied (used for free-exploration and orientation steps).
    Observe,
}

/// Selects which physics engine instantiates a `LessonPack`.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum LatticeMode {
    #[default]
    U1,
    D3,
    Su2,
    Plaquette2d,
}

impl LessonPack {
    /// Construct the concrete `PhysicsModel` for `step_idx`.
    pub fn build_model(&self, step_idx: usize) -> Box<dyn PhysicsModel> {
        let step = &self.steps[step_idx];
        match self.mode {
            LatticeMode::U1 => Box::new(U1Model::new(
                step.initial_sites.clone(),
                step.initial_links.clone(),
            )),
            LatticeMode::D3 => {
                let s: Vec<u8> = step.initial_sites.iter().map(|&v| v as u8).collect();
                let l: Vec<u8> = step.initial_links.iter().map(|&v| v as u8).collect();
                Box::new(D3Model::from_codes(&s, &l))
            }
            LatticeMode::Su2 => {
                let s: Vec<u8> = step.initial_sites.iter().map(|&v| v as u8).collect();
                let l: Vec<u8> = step.initial_links.iter().map(|&v| v as u8).collect();
                Box::new(Su2Model::from_codes(&s, &l))
            }
            LatticeMode::Plaquette2d => Box::new(Grid2DModel::new(
                step.initial_sites.clone(),
                step.initial_links.clone(),
            )),
        }
    }
}

/// Scans `dir` for `.yml`/`.yaml` lesson packs in sorted filename order.
pub fn load_all_packs(dir: &str) -> Result<Vec<LessonPack>, String> {
    let mut entries: Vec<_> = fs::read_dir(Path::new(dir))
        .map_err(|e| format!("Failed to read '{dir}': {e}"))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .and_then(|ext| ext.to_str())
                .map(|ext| ext.eq_ignore_ascii_case("yml") || ext.eq_ignore_ascii_case("yaml"))
                .unwrap_or(false)
        })
        .collect();
    entries.sort();

    if entries.is_empty() {
        return Err(format!("No .yml lesson packs found in '{dir}'"));
    }

    let mut packs = Vec::with_capacity(entries.len());
    for path in entries {
        let raw = fs::read_to_string(&path)
            .map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
        let pack: LessonPack = serde_yaml::from_str(&raw)
            .map_err(|e| format!("Invalid YAML in {}: {e}", path.display()))?;
        if !pack.steps.is_empty() {
            packs.push(pack);
        }
    }
    Ok(packs)
}
