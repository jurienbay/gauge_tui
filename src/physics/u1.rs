use crate::{
    lesson::GoalCondition,
    physics::{AnimState, PhysicsModel},
    scene::{ring_xy, NodeShape, Scene, SceneEdge, SceneGhost, SceneNode, ScenePlaquette},
};
use num_complex::Complex64;
use ratatui::style::Color;
use std::f64::consts::PI;

pub struct U1Model {
    pub sites: Vec<f64>,
    pub links: Vec<f64>,
    pub wave_time: f64,
    pub wave_playing: bool,
}

impl U1Model {
    pub fn new(sites: Vec<f64>, links: Vec<f64>) -> Self {
        Self {
            sites: sites.into_iter().map(wrap).collect(),
            links: links.into_iter().map(wrap).collect(),
            wave_time: 0.0,
            wave_playing: false,
        }
    }

    fn naive_tension(&self) -> f64 {
        let n = self.sites.len();
        (0..n)
            .map(|i| {
                let psi_i = Complex64::from_polar(1.0, self.sites[i]);
                let psi_next = Complex64::from_polar(1.0, self.sites[(i + 1) % n]);
                (psi_next - psi_i).norm_sqr()
            })
            .sum()
    }

    fn covariant_tension(&self) -> f64 {
        let n = self.sites.len();
        (0..n)
            .map(|i| {
                let psi_i = Complex64::from_polar(1.0, self.sites[i]);
                let psi_next = Complex64::from_polar(1.0, self.sites[(i + 1) % n]);
                let u_i = Complex64::from_polar(1.0, -self.links[i]);
                (u_i * psi_next - psi_i).norm_sqr()
            })
            .sum()
    }

    fn net_flux(&self) -> f64 {
        let w: Complex64 = self
            .links
            .iter()
            .map(|&a| Complex64::from_polar(1.0, -a))
            .product();
        -w.arg()
    }

    fn detector_visibility(&self) -> f64 {
        (0.5 * self.net_flux()).cos().powi(2)
    }

    fn wave_probs(&self) -> Vec<f64> {
        let n = self.sites.len();
        let center = (self.wave_time * 2.2) % ((n as f64 / 2.0) + 1.5);
        (0..n)
            .map(|x| {
                let (env_cw, env_ccw) = if self.wave_playing {
                    (
                        (-0.8 * (x as f64 - center).powi(2)).exp(),
                        (-0.8 * (((n - x) % n) as f64 - center).powi(2)).exp(),
                    )
                } else {
                    (1.0, 1.0)
                };
                let cw = Complex64::from_polar(0.5 * env_cw, -self.links[..x].iter().sum::<f64>());
                let ccw = Complex64::from_polar(0.5 * env_ccw, self.links[x..].iter().sum::<f64>());
                (cw + ccw).norm_sqr().clamp(0.0, 1.0)
            })
            .collect()
    }
}

pub fn wrap(mut a: f64) -> f64 {
    while a > PI {
        a -= 2.0 * PI;
    }
    while a <= -PI {
        a += 2.0 * PI;
    }
    a
}

impl PhysicsModel for U1Model {
    fn site_count(&self) -> usize {
        self.sites.len()
    }

    fn adjust(&mut self, cursor: usize, dir: i8) -> String {
        let idx = cursor / 2;
        let delta = if dir >= 0 { 0.25 } else { -0.25 };
        if cursor % 2 == 0 {
            self.sites[idx] = wrap(self.sites[idx] + delta);
        } else {
            self.links[idx] = wrap(self.links[idx] + delta);
        }
        "Adjusted U(1) angle by ±0.25 rad.".into()
    }

    fn step_gauge(&mut self, site: usize, delta_frac: f64) {
        let n = self.site_count();
        let prev = (site + n - 1) % n;
        let alpha = 0.50 * delta_frac;
        self.sites[site] = wrap(self.sites[site] + alpha);
        self.links[site] = wrap(self.links[site] - alpha);
        self.links[prev] = wrap(self.links[prev] + alpha);
    }

    fn fix_link(&mut self, link_idx: usize) {
        let n = self.site_count();
        if link_idx + 1 < n {
            let needed = self.links[link_idx];
            let site = link_idx + 1;
            self.sites[site] = wrap(self.sites[site] - needed);
            self.links[site] = wrap(self.links[site] + needed);
            self.links[link_idx] = 0.0;
        }
    }

    fn on_key(&mut self, ch: char) -> Option<String> {
        match ch {
            ' ' => {
                self.wave_playing = !self.wave_playing;
                Some(if self.wave_playing {
                    "Wavepacket interference pulse RUNNING.".into()
                } else {
                    "Wavepacket pulse PAUSED.".into()
                })
            }
            '1' => {
                let per = 0.0;
                self.links.fill(per);
                Some("Set Φ = 0.00 rad (Constructive interference: 100% at S3).".into())
            }
            '2' => {
                let per = PI / (self.site_count() as f64);
                self.links.fill(per);
                Some("Set Φ = π rad (Destructive interference: 0% at S3).".into())
            }
            _ => None,
        }
    }

    fn tick(&mut self, dt: f64) {
        if self.wave_playing {
            self.wave_time += dt;
        }
    }

    fn check_goal(&self, goal: &GoalCondition) -> bool {
        match *goal {
            GoalCondition::Observe => true,
            GoalCondition::NaiveTensionAbove { min } => self.naive_tension() >= min,
            GoalCondition::CovariantTensionBelow { max } => self.covariant_tension() <= max,
            GoalCondition::NaiveBreaksCovariant { min_diff } => {
                (self.naive_tension() - self.covariant_tension()).abs() >= min_diff
            }
            GoalCondition::FluxTrappedInLastLink { min_flux } => {
                let n = self.site_count();
                self.links[..n - 1].iter().all(|&a| a.abs() < 0.05)
                    && self.net_flux().abs() >= min_flux
            }
            GoalCondition::DestructiveInterference { max_detector } => {
                self.detector_visibility() <= max_detector
            }
            _ => false,
        }
    }

    fn build_scene(&self, cursor: usize, anim: Option<AnimState>) -> Scene {
        let n = self.site_count();
        let r = 68.0;
        let sel_idx = cursor / 2;
        let sel_site = cursor % 2 == 0;
        let probs = self.wave_probs();
        let flux = self.net_flux();
        let det = self.detector_visibility();

        let nodes = (0..n)
            .map(|i| {
                let (x, y) = ring_xy(i, n, r);
                let role = if i == 0 {
                    " IN"
                } else if i == n / 2 {
                    " DET"
                } else {
                    ""
                };
                let highlighted = matches!(anim, Some(AnimState::Gauge { site, .. }) if site == i);
                SceneNode {
                    x,
                    y,
                    label: format!("S{i}{role} {:+.2}", self.sites[i]),
                    selected: sel_site && sel_idx == i,
                    highlighted,
                    shape: NodeShape::Vector {
                        vx: self.sites[i].cos(),
                        vy: self.sites[i].sin(),
                        halo: probs[i],
                    },
                }
            })
            .collect();

        let edges = (0..n)
            .map(|i| {
                let highlighted =
                    matches!(anim, Some(AnimState::FixSweep { link_idx, .. }) if link_idx == i);
                SceneEdge {
                    from: ring_xy(i, n, r),
                    to: ring_xy((i + 1) % n, n, r),
                    label: format!("A{i}:{:+.2}", self.links[i]),
                    selected: !sel_site && sel_idx == i,
                    highlighted,
                    dial_angle: Some(self.links[i]),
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
            let blend = ((progress - 0.35) / 0.35).clamp(0.0, 1.0);
            let ang = self.sites[i] + blend * self.links[i];

            let verdict = if progress >= 0.75 {
                let err = (Complex64::from_polar(1.0, self.sites[i] + self.links[i])
                    - Complex64::from_polar(1.0, self.sites[next]))
                .norm_sqr();
                Some(if err < 0.02 {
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
                    vx: ang.cos(),
                    vy: ang.sin(),
                    halo: 0.0,
                },
                verdict,
            })
        } else {
            None
        };

        let i = sel_idx % n;
        let next = (i + 1) % n;
        let psi_i = Complex64::from_polar(1.0, self.sites[i]);
        let psi_next = Complex64::from_polar(1.0, self.sites[next]);
        let u_i = Complex64::from_polar(1.0, -self.links[i]);
        let raw_diff = (psi_next - psi_i).norm_sqr();
        let cov_diff = (u_i * psi_next - psi_i).norm_sqr();

        let (narration, narration_active) = match anim {
            Some(AnimState::Transport { from_site, progress }) if progress < 0.4 => (
                format!("Stage 1/3: Reading matter phase ψ_{from_site} = e^(i·{:+.2})", self.sites[from_site % n]),
                true,
            ),
            Some(AnimState::Transport { from_site, progress }) if progress < 0.75 => (
                format!("Stage 2/3: Parallel transporting across A{from_site} (+{:+.2} rad)", self.links[from_site % n]),
                true,
            ),
            Some(AnimState::Transport { from_site, .. }) => (
                format!("Stage 3/3: Comparing U_{from_site}·ψ_{from_site} against neighbor ψ_{}", (from_site + 1) % n),
                true,
            ),
            Some(AnimState::Gauge { site, progress }) => (
                format!("Gauge Transform ({:.0}%): ψ_{site} ↦ e^(iα)ψ_{site}, A_{{prev}} ↦ A_{{prev}}+α, A_{site} ↦ A_{site}−α", progress * 100.0),
                true,
            ),
            Some(AnimState::FixSweep { link_idx, .. }) => (
                format!("Gauge-Fix Sweep: Zeroing A{link_idx} → 0 and pushing flux forward..."),
                true,
            ),
            None => (
                "Press [t] Transport, [g] Gauge Transform, [f] Gauge-Fix Sweep, or [Space] Wave Pulse.".into(),
                false,
            ),
        };

        let max_e = 4.0 * n as f64;
        let naive = self.naive_tension();
        let cov = self.covariant_tension();

        Scene {
            title: "U(1) Abelian Gauge Ring (Complex64)".into(),
            controls_hint: "←/→ Select | ↑/↓ Twist | [t] Transport | [g] Gauge | [f] Fix | [Space] Pulse",
            narration,
            narration_active,
            nodes,
            edges,
            plaquettes: vec![ScenePlaquette {
                x: 0.0,
                y: 0.0,
                label: "Flux Φ".into(),
                curl: flux,
            }],
            ghost,
            naive_eq: format!(
                "Naive (Red):     |ψ{next} − ψ{i}|²        = |e^(i·{:+.2}) − e^(i·{:+.2})|²             = {raw_diff:.3}",
                self.sites[next], self.sites[i]
            ),
            covariant_eq: format!(
                "Covariant (Grn): |e^(−iA{i})ψ{next} − ψ{i}|² = |e^(−i·{:+.2})e^(i·{:+.2}) − e^(i·{:+.2})|² = {cov_diff:.3}",
                self.links[i], self.sites[next], self.sites[i]
            ),
            show_tension_bars: true,
            naive_ratio: naive / max_e,
            naive_label: format!("{naive:.3}"),
            covariant_ratio: cov / max_e,
            covariant_label: format!("{cov:.3}"),
            holonomy_line: format!(
                "Wilson Loop W = e^(−iΦ)  |  Flux Φ = {:+.3} rad ({:.0}°)  |  Detector S3 = cos²(Φ/2) = {:.0}%",
                flux,
                flux.to_degrees(),
                det * 100.0
            ),
            inspector_badge: if sel_site { format!("Site S{i}") } else { format!("Link A{i}") },
            inspector_is_site: sel_site,
            inspector_primary: if sel_site {
                format!("{:+.2} rad ({:.0}°)", self.sites[i], self.sites[i].to_degrees())
            } else {
                format!("{:+.2} rad ({:.0}°)", self.links[i], self.links[i].to_degrees())
            },
            inspector_secondary: if sel_site {
                "• Matter field ψ_x ∈ U(1)".into()
            } else {
                format!("• Connection U_{i} = e^(−iA_{i})")
            },
            proof_lines: vec![
             format!("• Active Edge A{i}:  θ{i} = {:+.3} rad,  A{i} = {:+.3} rad,  θ{next} = {:+.3} rad", self.sites[i], self.links[i], self.sites[next]),
             format!("• Naive |ψ{next} − ψ{i}|² = {raw_diff:.4}   vs.   Covariant |e^(−iA{i})ψ{next} − ψ{i}|² = {cov_diff:.4}"),
             format!("• Closed-Loop Flux Φ = {:+.3} rad   ⇒   Detector S3 = cos²(Φ/2) = {:.1}%", flux, det * 100.0),
         ],
        }
    }
}
