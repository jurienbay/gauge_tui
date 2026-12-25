use crate::{
    lesson::GoalCondition,
    physics::{AnimState, PhysicsModel},
    scene::{ring_xy, NodeShape, Scene, SceneEdge, SceneGhost, SceneNode, ScenePlaquette},
};
use nalgebra::{Matrix2, Vector2};
use num_complex::Complex64;
use ratatui::style::Color;
use std::f64::consts::PI;

pub type Spinor = Vector2<Complex64>;
pub type Su2Mat = Matrix2<Complex64>;

/// Pauli matrices σ_x, σ_y, σ_z in `nalgebra::Matrix2<Complex64>`.
pub fn pauli(axis: u8) -> Su2Mat {
    let zero = Complex64::new(0.0, 0.0);
    let one = Complex64::new(1.0, 0.0);
    let i = Complex64::new(0.0, 1.0);
    match axis % 3 {
        0 => Matrix2::new(zero, one, one, zero),
        1 => Matrix2::new(zero, -i, i, zero),
        _ => Matrix2::new(one, zero, zero, -one),
    }
}

/// SU(2) rotation matrix U = exp(-i * angle/2 * σ_axis) = cos(angle/2) I - i sin(angle/2) σ_axis.
pub fn su2_rot(axis: u8, angle: f64) -> Su2Mat {
    let c = Complex64::new((0.5 * angle).cos(), 0.0);
    let minus_i_s = Complex64::new(0.0, -(0.5 * angle).sin());
    Su2Mat::identity() * c + pauli(axis) * minus_i_s
}

/// Bloch vector (<σ_x>, <σ_y>, <σ_z>) for a normalized 2-component spinor |ψ>.
pub fn bloch_xyz(psi: Spinor) -> (f64, f64, f64) {
    let bx = (psi.adjoint() * pauli(0) * psi)[(0, 0)].re;
    let by = (psi.adjoint() * pauli(1) * psi)[(0, 0)].re;
    let bz = (psi.adjoint() * pauli(2) * psi)[(0, 0)].re;
    (bx, by, bz)
}

pub struct Su2Model {
    pub sites: Vec<Spinor>,
    pub links: Vec<Su2Mat>,
    pub active_axis: u8,
}

impl Su2Model {
    pub fn from_codes(site_codes: &[u8], link_codes: &[u8]) -> Self {
        let up = Spinor::new(Complex64::new(1.0, 0.0), Complex64::new(0.0, 0.0));
        let sites = site_codes
            .iter()
            .map(|&c| match c {
                0 => up,
                1 => su2_rot(1, PI) * up,
                2 => su2_rot(1, PI / 2.0) * up,
                3 => su2_rot(0, -PI / 2.0) * up,
                _ => su2_rot(1, 0.9) * up,
            })
            .collect();

        let links = link_codes
            .iter()
            .map(|&c| match c {
                0 => Su2Mat::identity(),
                1 => su2_rot(0, PI / 2.0),
                2 => su2_rot(1, PI / 2.0),
                3 => su2_rot(2, PI / 2.0),
                4 => su2_rot(0, PI),
                5 => su2_rot(1, PI),
                _ => su2_rot(2, PI),
            })
            .collect();

        Self {
            sites,
            links,
            active_axis: 0,
        }
    }

    fn axis_label(&self) -> &'static str {
        match self.active_axis % 3 {
            0 => "σ_x",
            1 => "σ_y",
            _ => "σ_z",
        }
    }

    fn naive_tension(&self) -> f64 {
        let n = self.sites.len();
        (0..n)
            .map(|i| (self.sites[(i + 1) % n] - self.sites[i]).norm_squared())
            .sum()
    }

    fn covariant_tension(&self) -> f64 {
        let n = self.sites.len();
        (0..n)
            .map(|i| (self.sites[(i + 1) % n] - self.links[i] * self.sites[i]).norm_squared())
            .sum()
    }

    /// Closed-loop Wilson matrix W = U_{N-1} * ... * U_0 ∈ SU(2).
    fn wilson_loop(&self) -> Su2Mat {
        self.links
            .iter()
            .fold(Su2Mat::identity(), |acc, &u| u * acc)
    }
}

impl PhysicsModel for Su2Model {
    fn site_count(&self) -> usize {
        self.sites.len()
    }

    fn adjust(&mut self, cursor: usize, dir: i8) -> String {
        let idx = cursor / 2;
        let delta = if dir >= 0 { 0.45 } else { -0.45 };
        let rot = su2_rot(self.active_axis, delta);
        if cursor % 2 == 0 {
            self.sites[idx] = rot * self.sites[idx];
        } else {
            self.links[idx] = rot * self.links[idx];
        }
        format!("Applied SU(2) rotation around {}.", self.axis_label())
    }

    fn secondary(&mut self, _cursor: usize) -> Option<String> {
        self.active_axis = (self.active_axis + 1) % 3;
        Some(format!(
            "Switched active Pauli generator to {}.",
            self.axis_label()
        ))
    }

    fn step_gauge(&mut self, site: usize, delta_frac: f64) {
        let n = self.site_count();
        let prev = (site + n - 1) % n;
        let g = su2_rot(1, (PI / 2.0) * delta_frac);
        self.sites[site] = g * self.sites[site];
        self.links[site] = self.links[site] * g.adjoint();
        self.links[prev] = g * self.links[prev];
    }

    fn fix_link(&mut self, link_idx: usize) {
        let n = self.site_count();
        if link_idx + 1 < n {
            let g = self.links[link_idx].adjoint();
            let site = link_idx + 1;
            self.sites[site] = g * self.sites[site];
            self.links[site] = self.links[site] * g.adjoint();
            self.links[link_idx] = g * self.links[link_idx];
        }
    }

    fn check_goal(&self, goal: &GoalCondition) -> bool {
        match *goal {
            GoalCondition::Observe => true,
            GoalCondition::Su2NaiveBreaksCovariant { min_diff } => {
                (self.naive_tension() - self.covariant_tension()).abs() >= min_diff
            }
            GoalCondition::Su2CovariantBelow { max } => self.covariant_tension() <= max,
            GoalCondition::Su2WilsonTraceBelow { max_half_trace } => {
                0.5 * self.wilson_loop().trace().re <= max_half_trace
            }
            _ => false,
        }
    }

    fn build_scene(&self, cursor: usize, anim: Option<AnimState>) -> Scene {
        let n = self.site_count();
        let r = 68.0;
        let sel_idx = cursor / 2;
        let sel_site = cursor % 2 == 0;
        let w = self.wilson_loop();
        let half_tr = 0.5 * w.trace().re;

        let nodes = (0..n)
            .map(|i| {
                let (x, y) = ring_xy(i, n, r);
                let (bx, _, bz) = bloch_xyz(self.sites[i]);
                let p_up = self.sites[i].x.norm_sqr();
                let highlighted = matches!(anim, Some(AnimState::Gauge { site, .. }) if site == i);
                SceneNode {
                    x,
                    y,
                    label: format!("S{i} ↑{:.0}%", p_up * 100.0),
                    selected: sel_site && sel_idx == i,
                    highlighted,
                    shape: NodeShape::Vector {
                        vx: bx,
                        vy: bz,
                        halo: 0.0,
                    },
                }
            })
            .collect();

        let edges = (0..n)
            .map(|i| {
                let ang = 2.0 * (0.5 * self.links[i].trace().re).clamp(-1.0, 1.0).acos();
                let highlighted =
                    matches!(anim, Some(AnimState::FixSweep { link_idx, .. }) if link_idx == i);
                SceneEdge {
                    from: ring_xy(i, n, r),
                    to: ring_xy((i + 1) % n, n, r),
                    label: format!("A{i}:{:.0}°", ang.to_degrees()),
                    selected: !sel_site && sel_idx == i,
                    highlighted,
                    dial_angle: None,
                }
            })
            .collect();

        let ghost = if let Some(AnimState::Transport {
            from_site,
            progress,
        }) = anim
        {
            let i = from_site % n;
            let next = (i + 1) % n;
            let (x0, y0) = ring_xy(i, n, r);
            let (x1, y1) = ring_xy(next, n, r);
            let ease = progress * progress * (3.0 - 2.0 * progress);
            let sp = if progress < 0.5 {
                self.sites[i]
            } else {
                self.links[i] * self.sites[i]
            };
            let (bx, _, bz) = bloch_xyz(sp);
            let verdict = if progress >= 0.75 {
                let err = (self.sites[next] - self.links[i] * self.sites[i]).norm_squared();
                Some(if err < 0.03 {
                    ("MATCH!", Color::LightGreen, (x1, y1))
                } else {
                    ("MISMATCH!", Color::LightRed, (x1, y1))
                })
            } else {
                None
            };
            Some(SceneGhost {
                x: x0 + (x1 - x0) * ease,
                y: y0 + (y1 - y0) * ease,
                shape: NodeShape::Vector {
                    vx: bx,
                    vy: bz,
                    halo: 0.0,
                },
                verdict,
            })
        } else {
            None
        };

        let i = sel_idx % n;
        let next = (i + 1) % n;
        let raw_d = (self.sites[next] - self.sites[i]).norm_squared();
        let cov_d = (self.sites[next] - self.links[i] * self.sites[i]).norm_squared();
        let max_e = 4.0 * n as f64;

        Scene {
            title: format!("SU(2) Non-Abelian Spinors — Generator: {} ([x] Switch)", self.axis_label()),
            controls_hint: "←/→ Select | ↑/↓ Rotate | [x] Switch Pauli Axis | [t] Transport | [g] Gauge | [f] Fix",
            narration: match anim {
                Some(active) => format!("Animating SU(2) operation: {:?}", active),
                None => "Press [x] to switch Pauli generators (σ_x, σ_y, σ_z), [t] Transport, [g] Gauge, [f] Fix.".into(),
            },
            narration_active: anim.is_some(),
            nodes,
            edges,
            plaquettes: vec![ScenePlaquette {
                x: 0.0,
                y: 0.0,
                label: "½Tr(W)".into(),
                curl: half_tr,
            }],
            ghost,
            naive_eq: format!("Naive (Red):     ‖ψ{next} − ψ{i}‖²   = {raw_d:.3}"),
            covariant_eq: format!("Covariant (Grn): ‖ψ{next} − U{i}ψ{i}‖² = {cov_d:.3}  (U{i} ∈ SU(2))"),
            show_tension_bars: true,
            naive_ratio: self.naive_tension() / max_e,
            naive_label: format!("{:.3}", self.naive_tension()),
            covariant_ratio: self.covariant_tension() / max_e,
            covariant_label: format!("{:.3}", self.covariant_tension()),
            holonomy_line: format!(
                "Non-Abelian Wilson Loop Trace: ½Tr(W) = {:+.3}   (+1 = I, −1 = −I 360° spinor flip)",
                half_tr
            ),
            inspector_badge: if sel_site { format!("Site S{i}") } else { format!("Link A{i}") },
            inspector_is_site: sel_site,
            inspector_primary: if sel_site {
                let (bx, by, bz) = bloch_xyz(self.sites[i]);
                format!("Bloch ({:+.1}, {:+.1}, {:+.1})", bx, by, bz)
            } else {
                let u = self.links[i];
                format!("Tr(U)={:+.2}", u.trace().re)
            },
            inspector_secondary: if sel_site {
                "• Spinor ψ_x ∈ ℂ²".into()
            } else {
                format!("• Matrix U_{i} ∈ SU(2)")
            },
            proof_lines: {
             let u = self.links[i];
             let sp = self.sites[i];
             vec![
                 format!("• Live 2×2 Matrix U{i} = [ ({:+.3}{:+.3}i)   ({:+.3}{:+.3}i) ]", u[(0, 0)].re, u[(0, 0)].im, u[(0, 1)].re, u[(0, 1)].im),
                 format!("                        [ ({:+.3}{:+.3}i)   ({:+.3}{:+.3}i) ]", u[(1, 0)].re, u[(1, 0)].im, u[(1, 1)].re, u[(1, 1)].im),
                 format!("• Live Spinor ψ{i} = [ ({:+.3}{:+.3}i),  ({:+.3}{:+.3}i) ]ᵀ   |   ½Tr(W) = {:+.4}", sp.x.re, sp.x.im, sp.y.re, sp.y.im, half_tr),
             ]
         },
        }
    }
}
