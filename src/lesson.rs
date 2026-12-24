use crate::dihedral::{DihedralRing, D4};
use crate::lattice::Lattice1D;
use crate::su2::Su2Ring;
use serde::Deserialize;
use std::fs;
use std::path::Path;

#[derive(Deserialize, Clone)]
pub struct LessonPack {
    pub title: String,
    pub steps: Vec<LessonStep>,
    #[serde(default)]
    pub mode: LatticeMode,
}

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

#[derive(Deserialize, Clone)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum GoalCondition {
    // --- U(1) goals ---
    /// Complete when naive tension rises above threshold (intro step)
    NaiveTensionAbove { min: f64 },
    /// Complete when covariant tension is below threshold
    CovariantTensionBelow { max: f64 },
    /// Complete when naive tension differs from covariant tension by at least `min_diff`
    NaiveBreaksCovariant { min_diff: f64 },
    /// Complete when first N-1 links are near zero while net flux remains non-zero
    FluxTrappedInLastLink { min_flux: f64 },
    /// flux close to \(\Phi = \pi\) and extinguished the detector at S3.
    DestructiveInterference { max_detector: f64 },

    // --- D4 Dihedral goals ---
    D4NaiveMismatchAbove { min: usize },
    D4CovariantZeroWithNaiveAbove { min_naive: usize },
    D4HolonomyNonTrivial,

    // --- SU(2) Spinor goals ---
    Su2NaiveBreaksCovariant { min_diff: f64 },
    Su2CovariantBelow { max: f64 },
    Su2WilsonTraceBelow { max_half_trace: f64 },

    /// Always ready (observation step)
    Observe,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum LatticeMode {
    #[default]
    U1,
    D4,
    Su2,
}


impl LessonStep {
    pub fn is_complete(&self, lattice: &Lattice1D) -> bool {
        match self.goal {
            GoalCondition::Observe => true,
            GoalCondition::NaiveTensionAbove { min } => lattice.naive_tension() >= min,
            GoalCondition::CovariantTensionBelow { max } => lattice.covariant_tension() <= max,
            GoalCondition::NaiveBreaksCovariant { min_diff } => {
                (lattice.naive_tension() - lattice.covariant_tension()).abs() >= min_diff
            }
            GoalCondition::FluxTrappedInLastLink { min_flux } => {
                let n = lattice.len();
                let prefix_zero = lattice.link_angles[..n - 1]
                    .iter()
                    .all(|&a| a.abs() < 0.05);
                prefix_zero && lattice.net_flux().abs() >= min_flux
            }
            GoalCondition::DestructiveInterference { max_detector } => {
                lattice.detector_visibility() <= max_detector
            }
            _ => false,
        }
    }

    pub fn is_complete_d4(&self, ring: &DihedralRing) -> bool {
        match self.goal {
            GoalCondition::Observe => true,
            GoalCondition::D4NaiveMismatchAbove { min } => ring.naive_mismatch() >= min,
            GoalCondition::D4CovariantZeroWithNaiveAbove { min_naive } => {
                ring.covariant_mismatch() == 0 && ring.naive_mismatch() >= min_naive
            }
            GoalCondition::D4HolonomyNonTrivial => {
                let n = ring.len();
                let prefix_id = ring.links[..n - 1].iter().all(|&u| u == D4::IDENTITY);
                prefix_id && ring.loop_holonomy() != D4::IDENTITY
            }
            _ => false,
        }
    }

    pub fn is_complete_su2(&self, ring: &Su2Ring) -> bool {
        match self.goal {
            GoalCondition::Observe => true,
            GoalCondition::Su2NaiveBreaksCovariant { min_diff } => {
                (ring.naive_tension() - ring.covariant_tension()).abs() >= min_diff
            }
            GoalCondition::Su2CovariantBelow { max } => ring.covariant_tension() <= max,
            GoalCondition::Su2WilsonTraceBelow { max_half_trace } => {
                ring.loop_holonomy().half_trace() <= max_half_trace
            }
            _ => false,
        }
    }
}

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
