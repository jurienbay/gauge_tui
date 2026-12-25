use crate::{
    lesson::GoalCondition,
    physics::{u1::wrap, AnimState, PhysicsModel},
    scene::{NodeShape, Scene, SceneEdge, SceneGhost, SceneNode, ScenePlaquette},
};
use num_complex::Complex64;
use ratatui::style::Color;

const ROWS: usize = 3;
const COLS: usize = 3;
const NUM_SITES: usize = 9;
const NUM_HLINKS: usize = 6;
const NUM_VLINKS: usize = 6;

pub struct Grid2DModel {
    pub sites: Vec<f64>,
    pub h_links: Vec<f64>,
    pub v_links: Vec<f64>,
}

impl Grid2DModel {
    pub fn new(initial_sites: Vec<f64>, initial_links: Vec<f64>) -> Self {
        let mut sites: Vec<f64> = initial_sites.into_iter().map(wrap).collect();
        sites.resize(NUM_SITES, 0.0);
        let mut links: Vec<f64> = initial_links.into_iter().map(wrap).collect();
        links.resize(NUM_HLINKS + NUM_VLINKS, 0.0);
        Self {
            sites,
            h_links: links[..NUM_HLINKS].to_vec(),
            v_links: links[NUM_HLINKS..].to_vec(),
        }
    }

    fn site_xy(r: usize, c: usize) -> (f64, f64) {
        (-64.0 + (c as f64) * 64.0, -62.0 + (r as f64) * 62.0)
    }

    /// Plaquette curl `F_xy = -(U_bot * U_right * U_top^* * U_left^*).arg()` via `Complex64`.
    fn curl(&self, pr: usize, pc: usize) -> f64 {
        let u_bot = Complex64::from_polar(1.0, -self.h_links[pr * 2 + pc]);
        let u_right = Complex64::from_polar(1.0, -self.v_links[pr * 3 + pc + 1]);
        let u_top = Complex64::from_polar(1.0, -self.h_links[(pr + 1) * 2 + pc]);
        let u_left = Complex64::from_polar(1.0, -self.v_links[pr * 3 + pc]);
        let u_plaq = u_bot * u_right * u_top.conj() * u_left.conj();
        -u_plaq.arg()
    }

    fn all_curls(&self) -> [f64; 4] {
        [
            self.curl(0, 0),
            self.curl(0, 1),
            self.curl(1, 0),
            self.curl(1, 1),
        ]
    }

    fn naive_tension(&self) -> f64 {
        let mut sum = 0.0;
        for r in 0..ROWS {
            for c in 0..(COLS - 1) {
                let a = Complex64::from_polar(1.0, self.sites[r * 3 + c]);
                let b = Complex64::from_polar(1.0, self.sites[r * 3 + c + 1]);
                sum += (b - a).norm_sqr();
            }
        }
        for r in 0..(ROWS - 1) {
            for c in 0..COLS {
                let a = Complex64::from_polar(1.0, self.sites[r * 3 + c]);
                let b = Complex64::from_polar(1.0, self.sites[(r + 1) * 3 + c]);
                sum += (b - a).norm_sqr();
            }
        }
        sum
    }

    fn covariant_tension(&self) -> f64 {
        let mut sum = 0.0;
        for r in 0..ROWS {
            for c in 0..(COLS - 1) {
                let a = Complex64::from_polar(1.0, self.sites[r * 3 + c]);
                let b = Complex64::from_polar(1.0, self.sites[r * 3 + c + 1]);
                let u = Complex64::from_polar(1.0, -self.h_links[r * 2 + c]);
                sum += (u * b - a).norm_sqr();
            }
        }
        for r in 0..(ROWS - 1) {
            for c in 0..COLS {
                let a = Complex64::from_polar(1.0, self.sites[r * 3 + c]);
                let b = Complex64::from_polar(1.0, self.sites[(r + 1) * 3 + c]);
                let u = Complex64::from_polar(1.0, -self.v_links[r * 3 + c]);
                sum += (u * b - a).norm_sqr();
            }
        }
        sum
    }

    fn apply_local_twist(&mut self, r: usize, c: usize, alpha: f64) {
        self.sites[r * 3 + c] = wrap(self.sites[r * 3 + c] + alpha);
        if c + 1 < COLS {
            self.h_links[r * 2 + c] = wrap(self.h_links[r * 2 + c] - alpha);
        }
        if c > 0 {
            self.h_links[r * 2 + c - 1] = wrap(self.h_links[r * 2 + c - 1] + alpha);
        }
        if r + 1 < ROWS {
            self.v_links[r * 3 + c] = wrap(self.v_links[r * 3 + c] - alpha);
        }
        if r > 0 {
            self.v_links[(r - 1) * 3 + c] = wrap(self.v_links[(r - 1) * 3 + c] + alpha);
        }
    }
}

impl PhysicsModel for Grid2DModel {
    fn site_count(&self) -> usize {
        NUM_SITES
    }

    fn selectable_count(&self) -> usize {
        NUM_SITES + NUM_HLINKS + NUM_VLINKS
    }

    fn site_for_cursor(&self, cursor: usize) -> usize {
        let c = cursor % self.selectable_count();
        if c < NUM_SITES {
            c
        } else if c < NUM_SITES + NUM_HLINKS {
            let h = c - NUM_SITES;
            (h / 2) * 3 + (h % 2)
        } else {
            c - NUM_SITES - NUM_HLINKS
        }
    }

    fn adjust(&mut self, cursor: usize, dir: i8) -> String {
        let delta = if dir >= 0 { 0.25 } else { -0.25 };
        let c = cursor % self.selectable_count();
        if c < NUM_SITES {
            self.sites[c] = wrap(self.sites[c] + delta);
            format!("Twisted Site S{c} by {delta:+.2} rad.")
        } else if c < NUM_SITES + NUM_HLINKS {
            let h = c - NUM_SITES;
            self.h_links[h] = wrap(self.h_links[h] + delta);
            format!("Adjusted Horizontal Link H{h} by {delta:+.2} rad.")
        } else {
            let v = c - NUM_SITES - NUM_HLINKS;
            self.v_links[v] = wrap(self.v_links[v] + delta);
            format!("Adjusted Vertical Link V{v} by {delta:+.2} rad.")
        }
    }

    fn step_gauge(&mut self, site: usize, delta_frac: f64) {
        let s = site % NUM_SITES;
        self.apply_local_twist(s / 3, s % 3, 0.50 * delta_frac);
    }

    fn fix_sweep_len(&self) -> usize {
        8
    }

    fn fix_link(&mut self, link_idx: usize) {
        match link_idx {
            0 => self.apply_local_twist(0, 1, self.h_links[0]),
            1 => self.apply_local_twist(0, 2, self.h_links[1]),
            2..=7 => {
                let v = link_idx - 2;
                self.apply_local_twist(v / 3 + 1, v % 3, self.v_links[v]);
            }
            _ => {}
        }
    }

    fn check_goal(&self, goal: &GoalCondition) -> bool {
        let curls = self.all_curls();
        match *goal {
            GoalCondition::Observe => true,
            GoalCondition::PlaquetteCurlZeroWithNaiveAbove { min_naive } => {
                curls.iter().all(|&f| f.abs() < 0.05) && self.naive_tension() >= min_naive
            }
            GoalCondition::PlaquetteFluxLocalized {
                target_plaquette,
                min_flux,
            } => {
                curls
                    .get(target_plaquette)
                    .map(|&f| f.abs() >= min_flux)
                    .unwrap_or(false)
                    && curls
                        .iter()
                        .enumerate()
                        .all(|(i, &f)| i == target_plaquette || f.abs() < 0.05)
            }
            GoalCondition::PlaquetteGaugeFixed => {
                self.h_links[0].abs() < 0.05
                    && self.h_links[1].abs() < 0.05
                    && self.v_links.iter().all(|&v| v.abs() < 0.05)
            }
            _ => false,
        }
    }

    fn build_scene(&self, cursor: usize, anim: Option<AnimState>) -> Scene {
        let c = cursor % self.selectable_count();
        let nodes = (0..NUM_SITES)
            .map(|s| {
                let (x, y) = Self::site_xy(s / 3, s % 3);
                SceneNode {
                    x,
                    y,
                    label: format!("S{s}"),
                    selected: c == s,
                    highlighted: matches!(anim, Some(AnimState::Gauge { site, .. }) if site == s),
                    shape: NodeShape::Vector {
                        vx: self.sites[s].cos(),
                        vy: self.sites[s].sin(),
                        halo: 0.0,
                    },
                }
            })
            .collect();

        let mut edges = Vec::with_capacity(NUM_HLINKS + NUM_VLINKS);
        for h in 0..NUM_HLINKS {
            let (r, col) = (h / 2, h % 2);
            edges.push(SceneEdge {
                from: Self::site_xy(r, col),
                to: Self::site_xy(r, col + 1),
                label: format!("H{h}:{:+.2}", self.h_links[h]),
                selected: c == NUM_SITES + h,
                highlighted: matches!(anim, Some(AnimState::FixSweep { link_idx, .. }) if link_idx == h && h < 2),
                dial_angle: None,
            });
        }
        for v in 0..NUM_VLINKS {
            let (r, col) = (v / 3, v % 3);
            edges.push(SceneEdge {
                from: Self::site_xy(r, col),
                to: Self::site_xy(r + 1, col),
                label: format!("V{v}:{:+.2}", self.v_links[v]),
                selected: c == NUM_SITES + NUM_HLINKS + v,
                highlighted: matches!(anim, Some(AnimState::FixSweep { link_idx, .. }) if link_idx == v + 2),
                dial_angle: None,
            });
        }

        let plaquettes = (0..2)
            .flat_map(|pr| {
                (0..2).map(move |pc| {
                    let (x0, y0) = Self::site_xy(pr, pc);
                    let (x1, y1) = Self::site_xy(pr + 1, pc + 1);
                    ScenePlaquette {
                        x: (x0 + x1) * 0.5,
                        y: (y0 + y1) * 0.5,
                        label: format!("P{}", pr * 2 + pc),
                        curl: self.curl(pr, pc),
                    }
                })
            })
            .collect();

        let ghost = if let Some(AnimState::Transport {
            from_site,
            progress,
        }) = anim
        {
            let s = from_site % NUM_SITES;
            let (pr, pc) = ((s / 3).min(1), (s % 3).min(1));
            let base = pr * 3 + pc;
            let pts = [
                Self::site_xy(pr, pc),
                Self::site_xy(pr, pc + 1),
                Self::site_xy(pr + 1, pc + 1),
                Self::site_xy(pr + 1, pc),
            ];
            let twists = [
                self.h_links[pr * 2 + pc],
                self.v_links[pr * 3 + pc + 1],
                -self.h_links[(pr + 1) * 2 + pc],
                -self.v_links[pr * 3 + pc],
            ];
            let scaled = progress.clamp(0.0, 0.9999) * 4.0;
            let leg = scaled.floor() as usize;
            let frac = scaled - leg as f64;
            let (p0, p1) = (pts[leg], pts[(leg + 1) % 4]);
            let ang = self.sites[base] + twists[..leg].iter().sum::<f64>() + frac * twists[leg];
            let verdict = if progress >= 0.9 {
                let f_xy = self.curl(pr, pc);
                Some(if f_xy.abs() < 0.03 {
                    ("F_xy = 0 (FLAT)", Color::LightGreen, pts[0])
                } else {
                    ("CURVATURE F_xy ≠ 0!", Color::LightRed, pts[0])
                })
            } else {
                None
            };
            Some(SceneGhost {
                x: p0.0 + (p1.0 - p0.0) * frac,
                y: p0.1 + (p1.1 - p0.1) * frac,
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

        let s = self.site_for_cursor(cursor);
        let (pr, pc) = ((s / 3).min(1), (s % 3).min(1));
        let p_idx = pr * 2 + pc;
        let curls = self.all_curls();
        let max_e = 48.0;

        let (badge, is_site, primary, secondary) = if c < NUM_SITES {
            (
                format!("Site S{c}"),
                true,
                format!("{:+.2} rad", self.sites[c]),
                format!("• Grid ({},{})", c / 3, c % 3),
            )
        } else if c < NUM_SITES + NUM_HLINKS {
            let h = c - NUM_SITES;
            (
                format!("Link H{h}"),
                false,
                format!("{:+.2} rad", self.h_links[h]),
                "• Horizontal (+x)".into(),
            )
        } else {
            let v = c - NUM_SITES - NUM_HLINKS;
            (
                format!("Link V{v}"),
                false,
                format!("{:+.2} rad", self.v_links[v]),
                "• Vertical (+y)".into(),
            )
        };

        Scene {
            title: "2D U(1) Plaquette Grid — Field Strength Tensor F_xy".into(),
            controls_hint: "←/→ Select (S/H/V) | ↑/↓ Twist | [t] Plaquette Loop | [g] Gauge | [f] Tree-Fix",
            narration: match anim {
                Some(AnimState::Transport { .. }) => format!("Walking counter-clockwise around plaquette P{p_idx} to measure holonomy F_xy..."),
                Some(AnimState::Gauge { site, .. }) => format!("Local gauge twist at S{site} — all 4 plaquette curls F_xy remain invariant!"),
                Some(AnimState::FixSweep { link_idx, .. }) => format!("Spanning-tree gauge-fix step {}/8...", link_idx + 1),
                None => "Press [t] to walk around a 1×1 plaquette loop, [g] for local twist, or [f] for spanning-tree fix.".into(),
            },
            narration_active: anim.is_some(),
            nodes,
            edges,
            plaquettes,
            ghost,
            naive_eq: format!(
                "Plaquette P{p_idx}:  F_xy = H{}({:+.2}) + V{}({:+.2}) − H{}({:+.2}) − V{}({:+.2})",
                pr * 2 + pc,
                self.h_links[pr * 2 + pc],
                pr * 3 + pc + 1,
                self.v_links[pr * 3 + pc + 1],
                (pr + 1) * 2 + pc,
                self.h_links[(pr + 1) * 2 + pc],
                pr * 3 + pc,
                self.v_links[pr * 3 + pc]
            ),
            covariant_eq: format!("Field Strength: F_xy(P{p_idx}) = {:+.3} rad  (strictly gauge-invariant!)", curls[p_idx]),
            show_tension_bars: true,
            naive_ratio: self.naive_tension() / max_e,
            naive_label: format!("{:.3}", self.naive_tension()),
            covariant_ratio: self.covariant_tension() / max_e,
            covariant_label: format!("{:.3}", self.covariant_tension()),
            holonomy_line: format!(
                "Curls F_xy:  P0(BL)={:+.2}   P1(BR)={:+.2}   P2(TL)={:+.2}   P3(TR)={:+.2} rad",
                curls[0], curls[1], curls[2], curls[3]
            ),
            inspector_badge: badge,
            inspector_is_site: is_site,
            inspector_primary: primary,
            inspector_secondary: secondary,
            proof_lines: vec![
             format!("• Active Plaquette P{p_idx}:  F_xy = {:+.3} rad", curls[p_idx]),
             format!("• Top Row Curls:     P2(TL) = {:+.3} rad   |   P3(TR) = {:+.3} rad", curls[2], curls[3]),
             format!("• Bottom Row Curls:  P0(BL) = {:+.3} rad   |   P1(BR) = {:+.3} rad", curls[0], curls[1]),
         ],
        }
    }
}
