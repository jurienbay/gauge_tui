use crate::models::GaugeModel;
use serde::Deserialize;
use std::fs;
use std::path::Path;

/// A thematic collection of interactive steps sharing a single symmetry group (`U1`, `D4`, or `Su2`).
#[derive(Deserialize, Clone)]
pub struct LessonPack {
    pub title: String,
    pub steps: Vec<LessonStep>,
    #[serde(default)]
    pub mode: LatticeMode,
}

/// A single guided experiment with an everyday analogy, physics breakdown, initial state, and completion goal.
#[derive(Deserialize, Clone)]
pub struct LessonStep {
    pub id: String,
    pub title: String,
    pub analogy: String,
    pub concept: String,
    pub task: String,
    pub initial_sites: Vec<f64>,
    pub initial_links: Vec<f64>,
    pub goal: GoalCondition,
}

/// Declarative goal conditions evaluated live against the active `GaugeModel`.
#[derive(Deserialize, Clone)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum GoalCondition {
    // --- U(1) Abelian Phase Ring Goals ---
    /// Complete when naive tension rises above threshold (introduces neighbor gradient energy).
    NaiveTensionAbove { min: f64 },
    /// Complete when gauge-covariant tension drops at or below threshold (true physical relaxation).
    CovariantTensionBelow { max: f64 },
    /// Complete when naive tension diverges from covariant tension by at least `min_diff` (proves gauge invariance).
    NaiveBreaksCovariant { min_diff: f64 },
    /// Complete when the first N-1 links are gauge-fixed near zero while closed-loop flux remains >= `min_flux`.
    FluxTrappedInLastLink { min_flux: f64 },
    /// Complete when enclosed flux approaches Φ = π and suppresses detector S3 intensity <= `max_detector`.
    DestructiveInterference { max_detector: f64 },

    // --- D3 Triangle Group goals ---
    D3SiteEquals { site: usize, code: u8 },
    D3PairDistinct,
    D3NaiveMismatchAbove { min: usize },
    D3CovariantZeroWithNaiveAbove { min_naive: usize },
    D3HolonomyNonTrivial,

    // --- D4 Dihedral Square Symmetry Goals ---
    /// Complete when naive corner clashes across neighboring squares reach at least `min`.
    D4NaiveMismatchAbove { min: usize },
    /// Complete when covariant clashes stay at 0 while naive clashes reach at least `min_naive`.
    D4CovariantZeroWithNaiveAbove { min_naive: usize },
    /// Complete when links A0..A_{N-2} are gauge-fixed to R0 (identity) while loop holonomy W != R0.
    D4HolonomyNonTrivial,

    // --- SU(2) Non-Abelian Spinor Goals ---
    /// Complete when naive spinor tension diverges from SU(2)-covariant tension by at least `min_diff`.
    Su2NaiveBreaksCovariant { min_diff: f64 },
    /// Complete when SU(2)-covariant spinor tension drops at or below `max`.
    Su2CovariantBelow { max: f64 },
    /// Complete when gauge-invariant Wilson loop trace (1/2)Tr(W) drops at or below `max_half_trace`.
    Su2WilsonTraceBelow { max_half_trace: f64 },

    // --- 2D Plaquette Grid goals ---
    /// Complete when all 4 plaquette curls F_xy are ~0 while naive tension >= `min_naive` (2D pure gauge).
    PlaquetteCurlZeroWithNaiveAbove { min_naive: f64 },
    /// Complete when `target_plaquette` encloses curl >= `min_flux` while all other plaquettes have F_xy ~ 0.
    PlaquetteFluxLocalized { target_plaquette: usize, min_flux: f64 },
    /// Complete when the 8 spanning-tree links (H0, H1, V0..V5) are gauge-fixed near 0.
    PlaquetteGaugeFixed,

    // --- Shared ---
    /// Always satisfied (used for free-exploration and orientation steps).
    Observe,
}

/// Selects which lattice gauge theory engine instantiates a `LessonPack`.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum LatticeMode {
    #[default]
    U1,
    D3,
    D4,
    Su2,
    Plaquette2d,
}

impl LessonPack {
    /// Factory method that constructs the concrete `GaugeModel` for `step_idx`.
    pub fn build_model(&self, step_idx: usize) -> Box<dyn GaugeModel> {
        let step = &self.steps[step_idx];
        match self.mode {
            LatticeMode::U1 => Box::new(crate::models::u1::U1Model::new(
                step.initial_sites.clone(),
                step.initial_links.clone(),
            )),
            LatticeMode::D3 => {
                let s: Vec<u8> = step.initial_sites.iter().map(|&v| v as u8).collect();
                let l: Vec<u8> = step.initial_links.iter().map(|&v| v as u8).collect();
                Box::new(crate::models::d3::D3Model::from_codes(&s, &l))
            }
            LatticeMode::D4 => {
                let s: Vec<u8> = step.initial_sites.iter().map(|&v| v as u8).collect();
                let l: Vec<u8> = step.initial_links.iter().map(|&v| v as u8).collect();
                Box::new(crate::models::dihedral::DihedralModel::from_codes(&s, &l))
            }
            LatticeMode::Su2 => {
                let s: Vec<u8> = step.initial_sites.iter().map(|&v| v as u8).collect();
                let l: Vec<u8> = step.initial_links.iter().map(|&v| v as u8).collect();
                Box::new(crate::models::su2::Su2Model::from_codes(&s, &l))
            }
            LatticeMode::Plaquette2d => {
                let s = step.initial_sites.clone();
                let l = step.initial_links.clone();
                Box::new(crate::models::plaquette2d::Plaquette2DModel::new(s, l))
            }
        }
    }
}

/// Scans `dir` for `.yml`/`.yaml` lesson packs in sorted filename order.
pub fn load_all_packs(dir: &str) -> Result<Vec<LessonPack>, String> {
    let dir_path = Path::new(dir);
    let mut entries: Vec<_> = fs::read_dir(dir_path)
        .map_err(|e| format!("Failed to read directory '{dir}': {e}"))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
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
