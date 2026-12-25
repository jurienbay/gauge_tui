use crate::{
    lesson::GoalCondition,
    physics::{AnimState, PhysicsModel},
    scene::{ring_xy, NodeShape, Scene, SceneEdge, SceneGhost, SceneNode},
};
use ratatui::style::Color;

/// Dihedral group D3 element: `g = r^rot * s^flipped`, where `r` is +120° CCW and `s` is vertical reflection.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct D3 {
    pub rot: u8,
    pub flipped: bool,
}

impl D3 {
    pub const IDENTITY: Self = Self {
        rot: 0,
        flipped: false,
    };

    pub fn new(rot: u8, flipped: bool) -> Self {
        Self {
            rot: rot % 3,
            flipped,
        }
    }

    pub fn from_code(code: u8) -> Self {
        Self {
            rot: code % 3,
            flipped: (code / 3) % 2 == 1,
        }
    }

    /// Group composition `self * other` using `s * r = r^2 * s`.
    pub fn mul(self, other: Self) -> Self {
        let r = if self.flipped {
            (self.rot + 3 - (other.rot % 3)) % 3
        } else {
            (self.rot + other.rot) % 3
        };
        Self {
            rot: r,
            flipped: self.flipped ^ other.flipped,
        }
    }

    pub fn inv(self) -> Self {
        if self.flipped {
            self
        } else {
            Self {
                rot: (3 - self.rot) % 3,
                flipped: false,
            }
        }
    }

    pub fn label(self) -> &'static str {
        match (self.flipped, self.rot % 3) {
            (false, 0) => "R0",
            (false, 1) => "R120",
            (false, 2) => "R240",
            (true, 0) => "F0",
            (true, 1) => "F120",
            _ => "F240",
        }
    }

    pub fn word(self) -> &'static str {
        match (self.flipped, self.rot % 3) {
            (false, 0) => "e",
            (false, 1) => "r",
            (false, 2) => "r²",
            (true, 0) => "s",
            (true, 1) => "r·s",
            _ => "r²·s",
        }
    }

    /// Vertex permutation `[Top, BL, BR]` from base `[1, 2, 3]`.
    pub fn vertices(self) -> [u8; 3] {
        let mut v = [1, 2, 3];
        if self.flipped {
            v = [v[0], v[2], v[1]];
        }
        for _ in 0..(self.rot % 3) {
            v = [v[2], v[0], v[1]];
        }
        v
    }

    pub fn mismatch(self, other: Self) -> usize {
        self.vertices()
            .iter()
            .zip(other.vertices())
            .filter(|(a, b)| *a != b)
            .count()
    }
}

pub struct D3Model {
    pub sites: Vec<D3>,
    pub links: Vec<D3>,
    pub gauge_accum: f64,
}

impl D3Model {
    pub fn from_codes(site_codes: &[u8], link_codes: &[u8]) -> Self {
        Self {
            sites: site_codes.iter().map(|&c| D3::from_code(c)).collect(),
            links: link_codes.iter().map(|&c| D3::from_code(c)).collect(),
            gauge_accum: 0.0,
        }
    }

    fn naive_mismatch(&self) -> usize {
        let n = self.sites.len();
        if n < 2 {
            return 0;
        }
        (0..n)
            .map(|i| self.sites[i].mismatch(self.sites[(i + 1) % n]))
            .sum()
    }

    fn covariant_mismatch(&self) -> usize {
        let n = self.sites.len();
        if n < 2 || self.links.len() < n {
            return 0;
        }
        (0..n)
            .map(|i| {
                self.links[i]
                    .mul(self.sites[i])
                    .mismatch(self.sites[(i + 1) % n])
            })
            .sum()
    }

    fn loop_holonomy(&self) -> D3 {
        self.links.iter().fold(D3::IDENTITY, |acc, &u| u.mul(acc))
    }

    fn apply_local_twist(&mut self, site: usize, g: D3) {
        let n = self.site_count();
        if n >= 3 && self.links.len() >= n {
            let prev = (site + n - 1) % n;
            self.sites[site] = g.mul(self.sites[site]);
            self.links[site] = self.links[site].mul(g.inv());
            self.links[prev] = g.mul(self.links[prev]);
        }
    }
}

impl PhysicsModel for D3Model {
    fn site_count(&self) -> usize {
        self.sites.len()
    }

    fn adjust(&mut self, cursor: usize, dir: i8) -> String {
        let idx = (cursor / 2) % self.site_count();
        let g = if dir >= 0 {
            D3::new(1, false)
        } else {
            D3::new(2, false)
        };
        if cursor % 2 == 0 || self.links.is_empty() {
            self.sites[idx] = g.mul(self.sites[idx]);
        } else {
            self.links[idx] = g.mul(self.links[idx]);
        }
        format!(
            "Applied generator {} (±120°).",
            if dir >= 0 { "r" } else { "r⁻¹" }
        )
    }

    fn secondary(&mut self, cursor: usize) -> Option<String> {
        let idx = (cursor / 2) % self.site_count();
        let s = D3::new(0, true);
        if cursor % 2 == 0 || self.links.is_empty() {
            self.sites[idx] = s.mul(self.sites[idx]);
        } else {
            self.links[idx] = s.mul(self.links[idx]);
        }
        Some("Applied reflection generator s.".into())
    }

    fn step_gauge(&mut self, site: usize, delta_frac: f64) {
        self.gauge_accum += delta_frac;
        if self.gauge_accum >= 0.99 {
            self.gauge_accum = 0.0;
            self.apply_local_twist(site, D3::new(1, true));
        }
    }

    fn fix_link(&mut self, link_idx: usize) {
        let n = self.site_count();
        if n >= 3 && link_idx + 1 < n {
            self.apply_local_twist(link_idx + 1, self.links[link_idx].inv());
        }
    }

    fn check_goal(&self, goal: &GoalCondition) -> bool {
        match *goal {
            GoalCondition::Observe => true,
            GoalCondition::D3SiteEquals { site, code } => {
                self.sites.get(site).copied() == Some(D3::from_code(code))
            }
            GoalCondition::D3PairDistinct => {
                self.sites.len() >= 2
                    && self.sites[0] != self.sites[1]
                    && self.sites[0].flipped
                    && self.sites[1].flipped
            }
            GoalCondition::D3NaiveMismatchAbove { min } => self.naive_mismatch() >= min,
            GoalCondition::D3CovariantZeroWithNaiveAbove { min_naive } => {
                self.covariant_mismatch() == 0 && self.naive_mismatch() >= min_naive
            }
            GoalCondition::D3HolonomyNonTrivial => {
                let n = self.site_count();
                n >= 3
                    && self.links[..n - 1].iter().all(|&u| u == D3::IDENTITY)
                    && self.loop_holonomy() != D3::IDENTITY
            }
            _ => false,
        }
    }

    fn build_scene(&self, cursor: usize, anim: Option<AnimState>) -> Scene {
        let n = self.site_count();
        let r = 68.0;
        let sel_idx = (cursor / 2) % n;
        let sel_site = cursor % 2 == 0 || self.links.is_empty();

        let nodes = (0..n)
            .map(|i| {
                let (x, y) = match n {
                    1 => (0.0, 0.0),
                    2 => (if i == 0 { -48.0 } else { 48.0 }, 0.0),
                    _ => ring_xy(i, n, r),
                };
                let s = self.sites[i];
                SceneNode {
                    x,
                    y,
                    label: format!("S{i}:{} ({})", s.label(), s.word()),
                    selected: sel_site && sel_idx == i,
                    highlighted: matches!(anim, Some(AnimState::Gauge { site, .. }) if site == i),
                    shape: NodeShape::Triangle {
                        vertices: s.vertices(),
                        flipped: s.flipped,
                    },
                }
            })
            .collect();

        let edges = if n >= 3 && self.links.len() >= n {
            (0..n)
                .map(|i| SceneEdge {
                    from: ring_xy(i, n, r),
                    to: ring_xy((i + 1) % n, n, r),
                    label: format!("A{i}:{}", self.links[i].label()),
                    selected: !sel_site && sel_idx == i,
                    highlighted: matches!(anim, Some(AnimState::FixSweep { link_idx, .. }) if link_idx == i),
                    dial_angle: None,
                })
                .collect()
        } else {
            vec![]
        };

        let ghost = if let Some(AnimState::Transport {
            from_site,
            progress,
        }) = anim
        {
            if n >= 3 && self.links.len() >= n {
                let i = from_site % n;
                let next = (i + 1) % n;
                let (x0, y0) = ring_xy(i, n, r);
                let (x1, y1) = ring_xy(next, n, r);
                let ease = progress * progress * (3.0 - 2.0 * progress);
                let tile = if progress < 0.5 {
                    self.sites[i]
                } else {
                    self.links[i].mul(self.sites[i])
                };
                let verdict = if progress >= 0.75 {
                    let clashes = self.links[i].mul(self.sites[i]).mismatch(self.sites[next]);
                    Some(if clashes == 0 {
                        ("MATCH!", Color::LightGreen, (x1, y1))
                    } else {
                        ("CLASH!", Color::LightRed, (x1, y1))
                    })
                } else {
                    None
                };
                Some(SceneGhost {
                    x: x0 + (x1 - x0) * ease,
                    y: y0 + (y1 - y0) * ease,
                    shape: NodeShape::Triangle {
                        vertices: tile.vertices(),
                        flipped: tile.flipped,
                    },
                    verdict,
                })
            } else {
                None
            }
        } else {
            None
        };

        let i = sel_idx;
        let next = (i + 1) % n;
        let (naive_eq, covariant_eq) = if n >= 3 && self.links.len() >= n {
            let prod = self.links[i].mul(self.sites[i]);
            (
                format!(
                    "Naive (Red):     s{i} vs s{next}     = {} vs {} → {} clashes",
                    self.sites[i].label(),
                    self.sites[next].label(),
                    self.sites[i].mismatch(self.sites[next])
                ),
                format!(
                    "Covariant (Grn): U{i}·s{i} vs s{next} = {}·{} (={}) vs {} → {} clashes",
                    self.links[i].label(),
                    self.sites[i].label(),
                    prod.label(),
                    self.sites[next].label(),
                    prod.mismatch(self.sites[next])
                ),
            )
        } else {
            (
                "Presentation:    D₃ = ⟨ r, s | r³ = e,  s² = e,  s·r = r²·s ⟩".into(),
                format!(
                    "Active State:    S{i} = {} ({})  |  Vertices {:?}",
                    self.sites[i].label(),
                    self.sites[i].word(),
                    self.sites[i].vertices()
                ),
            )
        };

        let max_m = (3 * n).max(1) as f64;
        let hol = self.loop_holonomy();

        Scene {
            title: "Dihedral Group D₃ — Triangle Symmetries".into(),
            controls_hint: "←/→ Select | ↑/↓ Generator r (±120°) | [x] Generator s (flip) | [t] Transport | [g] Gauge | [f] Fix",
            narration: match anim {
                Some(AnimState::Transport { from_site, .. }) => format!("Parallel transporting S{from_site} across A{from_site}: U_{from_site} · s_{from_site}"),
                Some(AnimState::Gauge { site, .. }) => format!("Applying local D₃ gauge transformation at S{site}..."),
                Some(AnimState::FixSweep { link_idx, .. }) => format!("Gauge-fixing link A{link_idx} → R0..."),
                None => "Use ↑/↓ for rotation generator r, [x] for reflection generator s.".into(),
            },
            narration_active: anim.is_some(),
            nodes,
            edges,
            plaquettes: vec![],
            ghost,
            naive_eq,
            covariant_eq,
            show_tension_bars: n >= 3,
            naive_ratio: self.naive_mismatch() as f64 / max_m,
            naive_label: format!("{} / {}", self.naive_mismatch(), 3 * n),
            covariant_ratio: self.covariant_mismatch() as f64 / max_m,
            covariant_label: format!("{} / {}", self.covariant_mismatch(), 3 * n),
            holonomy_line: if n >= 3 {
                format!("Closed-Loop Holonomy W = {} ({})", hol.label(), hol.word())
            } else {
                format!("D₃ Order = 6  |  Non-Abelian Relation: s·r = r²·s (r·s = F120 ≠ s·r = F240)")
            },
            inspector_badge: if sel_site { format!("Site S{i}") } else { format!("Link A{i}") },
            inspector_is_site: sel_site,
            inspector_primary: if sel_site {
                format!("{} = {}", self.sites[i].label(), self.sites[i].word())
            } else {
                format!("{} = {}", self.links[i].label(), self.links[i].word())
            },
            inspector_secondary: format!("• Vertices {:?}", if sel_site { self.sites[i].vertices() } else { self.links[i].vertices() }),
            proof_lines: vec![
             format!("• Selected Site S{i}:  {} = {}   |   Inverse = {}", self.sites[i].label(), self.sites[i].word(), self.sites[i].inv().label()),
             format!("• Vertex Permutation [Top, BL, BR] = {:?}", self.sites[i].vertices()),
             if n >= 3 && self.links.len() >= n {
                 format!("• Closed-Loop Wilson Holonomy W = {} ({})", hol.label(), hol.word())
             } else {
                 "• Generators: r = +120° rotation, s = vertical reflection (s·r = r²·s)".into()
             },
         ],
        }
    }
}
