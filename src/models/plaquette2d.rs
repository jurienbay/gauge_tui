use crate::{
    lesson::GoalCondition,
    math::{wrap_angle, Complex},
    models::{GaugeModel, InspectorReadout, ModelTelemetry, TransportAnim},
};
use ratatui::{
    style::{Color, Modifier, Style},
    text::Span,
    widgets::canvas::{Circle, Context, Line as CanvasLine},
};
use std::f64::consts::PI;

const ROWS: usize = 3;
const COLS: usize = 3;
const NUM_SITES: usize = ROWS * COLS; // 9 sites: S0..S8
const NUM_HLINKS: usize = ROWS * (COLS - 1); // 6 horizontal links: H0..H5
const NUM_VLINKS: usize = (ROWS - 1) * COLS; // 6 vertical links: V0..V5

#[derive(Clone, Copy, PartialEq, Eq)]
enum GridSelection {
    Site(usize),
    HLink(usize),
    VLink(usize),
}

/// 2D U(1) Lattice Gauge Theory on a 3x3 site mesh (4 elementary 1x1 square plaquettes).
/// Coordinates use standard math orientation: row 0 is at the bottom, row 2 is at the top.
pub struct Plaquette2DModel {
    /// Matter phase angles at each of the 9 sites `(r, c)` indexed by `r * 3 + c`.
    pub sites: Vec<f64>,
    /// Horizontal gauge links `(r, c) -> (r, c+1)` indexed by `r * 2 + c` (r in 0..3, c in 0..2).
    pub h_links: Vec<f64>,
    /// Vertical gauge links `(r, c) -> (r+1, c)` indexed by `r * 3 + c` (r in 0..2, c in 0..3).
    pub v_links: Vec<f64>,
}

impl Plaquette2DModel {
    /// Construct from YAML arrays:
    /// - `initial_sites`: 9 site phases (bottom-left S0 to top-right S8)
    /// - `initial_links`: 12 link angles (`[H0..H5, V0..V5]`)
    pub fn new(initial_sites: Vec<f64>, initial_links: Vec<f64>) -> Self {
        let mut sites: Vec<f64> = initial_sites.into_iter().map(wrap_angle).collect();
        sites.resize(NUM_SITES, 0.0);

        let mut links: Vec<f64> = initial_links.into_iter().map(wrap_angle).collect();
        links.resize(NUM_HLINKS + NUM_VLINKS, 0.0);

        let h_links = links[..NUM_HLINKS].to_vec();
        let v_links = links[NUM_HLINKS..].to_vec();

        Self {
            sites,
            h_links,
            v_links,
        }
    }

    fn decode_cursor(&self, cursor: usize) -> GridSelection {
        let c = cursor % self.selectable_count();
        if c < NUM_SITES {
            GridSelection::Site(c)
        } else if c < NUM_SITES + NUM_HLINKS {
            GridSelection::HLink(c - NUM_SITES)
        } else {
            GridSelection::VLink(c - NUM_SITES - NUM_HLINKS)
        }
    }

    /// Canvas `(x, y)` coordinates for site `(r, c)` on a centered 2D mesh.
    fn site_xy(r: usize, c: usize) -> (f64, f64) {
        let x = -64.0 + (c as f64) * 64.0;
        let y = -62.0 + (r as f64) * 62.0;
        (x, y)
    }

    /// Counter-clockwise magnetic flux curl `F_xy` around plaquette `(pr, pc)` (`pr` in 0..2, `pc` in 0..2):
    ///   Phi = wrap(H_{pr, pc} + V_{pr, pc+1} - H_{pr+1, pc} - V_{pr, pc})
    /// Completely invariant under any local gauge transformation!
    fn plaquette_curl(&self, pr: usize, pc: usize) -> f64 {
        let bottom = self.h_links[pr * 2 + pc];
        let right = self.v_links[pr * 3 + (pc + 1)];
        let top = self.h_links[(pr + 1) * 2 + pc];
        let left = self.v_links[pr * 3 + pc];
        wrap_angle(bottom + right - top - left)
    }

    fn all_curls(&self) -> [f64; 4] {
        [
            self.plaquette_curl(0, 0),
            self.plaquette_curl(0, 1),
            self.plaquette_curl(1, 0),
            self.plaquette_curl(1, 1),
        ]
    }

    /// Naive kinetic tension across all 12 links (ignores gauge fields — fooled by local twists).
    fn naive_tension(&self) -> f64 {
        let mut sum = 0.0;
        for r in 0..ROWS {
            for c in 0..(COLS - 1) {
                let s0 = self.sites[r * 3 + c];
                let s1 = self.sites[r * 3 + (c + 1)];
                sum += Complex::from_polar(1.0, s1)
                    .sub(Complex::from_polar(1.0, s0))
                    .norm_sq();
            }
        }
        for r in 0..(ROWS - 1) {
            for c in 0..COLS {
                let s0 = self.sites[r * 3 + c];
                let s1 = self.sites[(r + 1) * 3 + c];
                sum += Complex::from_polar(1.0, s1)
                    .sub(Complex::from_polar(1.0, s0))
                    .norm_sq();
            }
        }
        sum
    }

    /// Covariant kinetic tension across all 12 links (uses `e^(-i A_link)` — 100% gauge invariant).
    fn covariant_tension(&self) -> f64 {
        let mut sum = 0.0;
        for r in 0..ROWS {
            for c in 0..(COLS - 1) {
                let s0 = self.sites[r * 3 + c];
                let s1 = self.sites[r * 3 + (c + 1)];
                let u = Complex::from_polar(1.0, -self.h_links[r * 2 + c]);
                sum += u
                    .mul(Complex::from_polar(1.0, s1))
                    .sub(Complex::from_polar(1.0, s0))
                    .norm_sq();
            }
        }
        for r in 0..(ROWS - 1) {
            for c in 0..COLS {
                let s0 = self.sites[r * 3 + c];
                let s1 = self.sites[(r + 1) * 3 + c];
                let u = Complex::from_polar(1.0, -self.v_links[r * 3 + c]);
                sum += u
                    .mul(Complex::from_polar(1.0, s1))
                    .sub(Complex::from_polar(1.0, s0))
                    .norm_sq();
            }
        }
        sum
    }

    /// Apply a local U(1) gauge rotation by `alpha` at grid site `(r, c)`:
    ///   theta_{r,c} -> theta_{r,c} + alpha
    ///   outgoing links (right H_{r,c}, up V_{r,c})       -> A - alpha
    ///   incoming links (left H_{r,c-1}, down V_{r-1,c}) -> A + alpha
    fn apply_local_twist(&mut self, r: usize, c: usize, alpha: f64) {
        self.sites[r * 3 + c] = wrap_angle(self.sites[r * 3 + c] + alpha);

        if c + 1 < COLS {
            let idx = r * 2 + c;
            self.h_links[idx] = wrap_angle(self.h_links[idx] - alpha);
        }
        if c > 0 {
            let idx = r * 2 + (c - 1);
            self.h_links[idx] = wrap_angle(self.h_links[idx] + alpha);
        }
        if r + 1 < ROWS {
            let idx = r * 3 + c;
            self.v_links[idx] = wrap_angle(self.v_links[idx] - alpha);
        }
        if r > 0 {
            let idx = (r - 1) * 3 + c;
            self.v_links[idx] = wrap_angle(self.v_links[idx] + alpha);
        }
    }
}

impl GaugeModel for Plaquette2DModel {
    fn len(&self) -> usize {
        NUM_SITES
    }

    fn selectable_count(&self) -> usize {
        NUM_SITES + NUM_HLINKS + NUM_VLINKS // 21 selectable elements
    }

    fn site_for_cursor(&self, cursor: usize) -> usize {
        match self.decode_cursor(cursor) {
            GridSelection::Site(s) => s,
            GridSelection::HLink(h) => (h / 2) * 3 + (h % 2),
            GridSelection::VLink(v) => v,
        }
    }

    fn adjust_selected(&mut self, cursor: usize, dir: i8) -> String {
        let delta = if dir >= 0 { 0.25 } else { -0.25 };
        match self.decode_cursor(cursor) {
            GridSelection::Site(s) => {
                self.sites[s] = wrap_angle(self.sites[s] + delta);
                format!("Twisted Site S{s} phase -> Naive tension changed; plaquette curls F_xy untouched!")
            }
            GridSelection::HLink(h) => {
                self.h_links[h] = wrap_angle(self.h_links[h] + delta);
                format!("Adjusted horizontal link H{h} -> Adjacent plaquette curls F_xy updated!")
            }
            GridSelection::VLink(v) => {
                self.v_links[v] = wrap_angle(self.v_links[v] + delta);
                format!("Adjusted vertical link V{v} -> Adjacent plaquette curls F_xy updated!")
            }
        }
    }

    fn secondary_action(&mut self, _cursor: usize) -> Option<String> {
        None
    }

    fn local_gauge_transform(&mut self, site: usize) -> String {
        let s = site % NUM_SITES;
        let (r, c) = (s / 3, s % 3);
        self.apply_local_twist(r, c, 0.50);
        format!(
            "Local U(1) twist at S{s} ({r},{c}): Red Naive tension jumped, while Green tension & all 4 curls F_xy stayed INVARIANT!"
        )
    }

    /// Maximal spanning-tree gauge fix on the 3x3 grid:
    /// 1. Zero out bottom-row horizontal links H0, H1 by sweeping left-to-right along row 0.
    /// 2. Zero out all 6 vertical links V0..V5 by sweeping upward from row 0 to row 2.
    /// All 8 tree links become 0.00, while physical curls F_xy remain intact on H2..H5!
    fn axial_gauge_fix(&mut self) -> String {
        for c in 0..(COLS - 1) {
            let needed = self.h_links[c];
            self.apply_local_twist(0, c + 1, needed);
        }
        for r in 0..(ROWS - 1) {
            for c in 0..COLS {
                let needed = self.v_links[r * 3 + c];
                self.apply_local_twist(r + 1, c, needed);
            }
        }
        "Spanning-tree gauge-fixed 8 links (H0, H1 & V0..V5) to 0.00! Physical magnetic curls F_xy stay preserved.".into()
    }

    fn check_goal(&self, goal: &GoalCondition) -> bool {
        let curls = self.all_curls();
        match *goal {
            GoalCondition::Observe => true,
            GoalCondition::PlaquetteCurlZeroWithNaiveAbove { min_naive } => {
                let all_flat = curls.iter().all(|&f| f.abs() < 0.05);
                all_flat && self.naive_tension() >= min_naive
            }
            GoalCondition::PlaquetteFluxLocalized {
                target_plaquette,
                min_flux,
            } => {
                let target_ok = curls
                    .get(target_plaquette)
                    .map(|&f| f.abs() >= min_flux)
                    .unwrap_or(false);
                let others_zero = curls
                    .iter()
                    .enumerate()
                    .all(|(idx, &f)| idx == target_plaquette || f.abs() < 0.05);
                target_ok && others_zero
            }
            GoalCondition::PlaquetteGaugeFixed => {
                let bottom_h_zero = self.h_links[0].abs() < 0.05 && self.h_links[1].abs() < 0.05;
                let all_v_zero = self.v_links.iter().all(|&v| v.abs() < 0.05);
                bottom_h_zero && all_v_zero
            }
            _ => false,
        }
    }

    fn inspect(&self, cursor: usize) -> InspectorReadout {
        match self.decode_cursor(cursor) {
            GridSelection::Site(s) => {
                let (r, c) = (s / 3, s % 3);
                let rad = self.sites[s];
                InspectorReadout {
                    badge: format!("Site S{s}"),
                    is_site: true,
                    primary: format!("{:+.2} rad ({:.0}°)", rad, rad.to_degrees()),
                    secondary: format!("• Grid ({r},{c}) matter"),
                }
            }
            GridSelection::HLink(h) => {
                let (r, c) = (h / 2, h % 2);
                let rad = self.h_links[h];
                InspectorReadout {
                    badge: format!("Link H{h}"),
                    is_site: false,
                    primary: format!("{:+.2} rad ({:.0}°)", rad, rad.to_degrees()),
                    secondary: format!("• S{}→S{} (+x)", r * 3 + c, r * 3 + c + 1),
                }
            }
            GridSelection::VLink(v) => {
                let (r, c) = (v / 3, v % 3);
                let rad = self.v_links[v];
                InspectorReadout {
                    badge: format!("Link V{v}"),
                    is_site: false,
                    primary: format!("{:+.2} rad ({:.0}°)", rad, rad.to_degrees()),
                    secondary: format!("• S{}→S{} (+y)", r * 3 + c, (r + 1) * 3 + c),
                }
            }
        }
    }

    fn telemetry(&self) -> ModelTelemetry {
        let max_e = 4.0 * (NUM_HLINKS + NUM_VLINKS) as f64;
        let naive = self.naive_tension();
        let cov = self.covariant_tension();
        let c = self.all_curls();

        ModelTelemetry {
            canvas_title: "2D U(1) Plaquette Mesh — Local Magnetic Field Curls F_xy".into(),
            controls_hint: "←/→ Select (S/H/V) | ↑/↓ Twist | [t] Plaquette Loop | [g] Gauge | [f] Tree-Fix",
            show_tension_bars: true,
            naive_title: "Naive 2D Tension (Fooled!)",
            naive_ratio: naive / max_e,
            naive_label: format!("{naive:.3}"),
            covariant_title: "Covariant 2D Tension (Invariant!)",
            covariant_ratio: cov / max_e,
            covariant_label: format!("{cov:.3}"),
            holonomy_summary: format!(
                "Curls F_xy:  P0(BL)={:+.2}   P1(BR)={:+.2}   P2(TL)={:+.2}   P3(TR)={:+.2} rad",
                c[0], c[1], c[2], c[3]
            ),
        }
    }

    fn paint_canvas(&self, ctx: &mut Context, cursor: usize, transport: Option<TransportAnim>) {
        let sel = self.decode_cursor(cursor);
        let site_r = 9.5;

        // 1. Plaquette Centers (P0..P3): Local Magnetic Curl Rings F_xy
        for pr in 0..2 {
            for pc in 0..2 {
                let p_idx = pr * 2 + pc;
                let (x0, y0) = Self::site_xy(pr, pc);
                let (x1, y1) = Self::site_xy(pr + 1, pc + 1);
                let cx = (x0 + x1) * 0.5;
                let cy = (y0 + y1) * 0.5;

                let curl = self.plaquette_curl(pr, pc);
                let strength = (curl.abs() / PI).clamp(0.0, 1.0);
                let ring_col = if strength < 0.05 {
                    Color::DarkGray
                } else if curl > 0.0 {
                    Color::LightCyan
                } else {
                    Color::LightRed
                };

                ctx.draw(&Circle {
                    x: cx,
                    y: cy,
                    radius: 10.0 + 8.0 * strength,
                    color: ring_col,
                });
                if strength > 0.45 {
                    ctx.draw(&Circle {
                        x: cx,
                        y: cy,
                        radius: 15.0,
                        color: ring_col,
                    });
                }

                ctx.print(
                    cx - 11.0,
                    cy + 2.0,
                    Span::styled(
                        format!("P{p_idx}"),
                        Style::default().fg(ring_col).add_modifier(Modifier::BOLD),
                    ),
                );
                ctx.print(
                    cx - 13.0,
                    cy - 5.0,
                    Span::styled(format!("{:+.2}", curl), Style::default().fg(ring_col)),
                );
            }
        }

        // 2. Horizontal Links (H0..H5)
        for r in 0..ROWS {
            for c in 0..(COLS - 1) {
                let h = r * 2 + c;
                let (x0, y0) = Self::site_xy(r, c);
                let (x1, _y1) = Self::site_xy(r, c + 1);
                let is_sel = sel == GridSelection::HLink(h);
                let col = if is_sel { Color::LightMagenta } else { Color::Magenta };

                ctx.draw(&CanvasLine {
                    x1: x0 + site_r + 1.5,
                    y1: y0,
                    x2: x1 - site_r - 1.5,
                    y2: y0,
                    color: col,
                });

                let mx = (x0 + x1) * 0.5;
                let val = self.h_links[h];
                let lbl = if is_sel {
                    format!(">H{h}:{:+.2}<", val)
                } else {
                    format!("H{h}:{:+.2}", val)
                };
                ctx.print(
                    mx - 12.0,
                    y0 + 3.5,
                    Span::styled(
                        lbl,
                        Style::default().fg(col).add_modifier(if is_sel {
                            Modifier::BOLD
                        } else {
                            Modifier::empty()
                        }),
                    ),
                );
            }
        }

        // 3. Vertical Links (V0..V5)
        for r in 0..(ROWS - 1) {
            for c in 0..COLS {
                let v = r * 3 + c;
                let (x0, y0) = Self::site_xy(r, c);
                let (_x1, y1) = Self::site_xy(r + 1, c);
                let is_sel = sel == GridSelection::VLink(v);
                let col = if is_sel { Color::LightMagenta } else { Color::Magenta };

                ctx.draw(&CanvasLine {
                    x1: x0,
                    y1: y0 + site_r + 1.5,
                    x2: x0,
                    y2: y1 - site_r - 1.5,
                    color: col,
                });

                let my = (y0 + y1) * 0.5;
                let val = self.v_links[v];
                let lbl = if is_sel {
                    format!(">V{v}:{:+.2}<", val)
                } else {
                    format!("V{v}:{:+.2}", val)
                };
                ctx.print(
                    x0 + 3.0,
                    my - 1.0,
                    Span::styled(
                        lbl,
                        Style::default().fg(col).add_modifier(if is_sel {
                            Modifier::BOLD
                        } else {
                            Modifier::empty()
                        }),
                    ),
                );
            }
        }

        // 4. Parallel Transport Loop Ghost (`[t]` key):
        // Glides counter-clockwise around the plaquette anchored at `from_site` (clamped to 0..2 x 0..2),
        // accumulating all 4 link twists so returning to the start displays the local curl F_xy!
        if let Some(anim) = transport {
            let s = anim.from_site % NUM_SITES;
            let pr = (s / 3).min(1);
            let pc = (s % 3).min(1);
            let base_site = pr * 3 + pc;

            let corners = [
                Self::site_xy(pr, pc),
                Self::site_xy(pr, pc + 1),
                Self::site_xy(pr + 1, pc + 1),
                Self::site_xy(pr + 1, pc),
            ];
            let edge_twists = [
                self.h_links[pr * 2 + pc],
                self.v_links[pr * 3 + (pc + 1)],
                -self.h_links[(pr + 1) * 2 + pc],
                -self.v_links[pr * 3 + pc],
            ];

            let scaled = (anim.progress.clamp(0.0, 0.9999)) * 4.0;
            let leg = scaled.floor() as usize;
            let frac = scaled - (leg as f64);

            let (p0, p1) = (corners[leg], corners[(leg + 1) % 4]);
            let gx = p0.0 + (p1.0 - p0.0) * frac;
            let gy = p0.1 + (p1.1 - p0.1) * frac;

            let completed_twist: f64 = edge_twists[..leg].iter().sum();
            let ghost_angle =
                self.sites[base_site] + completed_twist + frac * edge_twists[leg];

            ctx.draw(&Circle {
                x: gx,
                y: gy,
                radius: site_r - 1.5,
                color: Color::LightCyan,
            });
            ctx.draw(&CanvasLine {
                x1: gx,
                y1: gy,
                x2: gx + (site_r - 2.0) * ghost_angle.cos(),
                y2: gy + (site_r - 2.0) * ghost_angle.sin(),
                color: Color::LightCyan,
            });
        }

        // 5. Sites (S0..S8)
        for r in 0..ROWS {
            for c in 0..COLS {
                let s = r * 3 + c;
                let (cx, cy) = Self::site_xy(r, c);
                let is_sel = sel == GridSelection::Site(s);
                let phase = self.sites[s];
                let col = if is_sel { Color::LightYellow } else { Color::Yellow };

                ctx.draw(&Circle { x: cx, y: cy, radius: site_r, color: col });
                if is_sel {
                    ctx.draw(&Circle {
                        x: cx,
                        y: cy,
                        radius: site_r - 1.5,
                        color: Color::White,
                    });
                }
                ctx.draw(&CanvasLine {
                    x1: cx,
                    y1: cy,
                    x2: cx + (site_r - 2.0) * phase.cos(),
                    y2: cy + (site_r - 2.0) * phase.sin(),
                    color: if is_sel { Color::White } else { Color::LightYellow },
                });

                let lbl = if is_sel {
                    format!(">[S{s}]<")
                } else {
                    format!("S{s}")
                };
                ctx.print(
                    cx - 7.0,
                    cy - site_r - 5.5,
                    Span::styled(
                        lbl,
                        Style::default().fg(col).add_modifier(if is_sel {
                            Modifier::BOLD
                        } else {
                            Modifier::empty()
                        }),
                    ),
                );
            }
        }
    }

    fn live_equations(&self, cursor: usize) -> crate::models::LiveEquations {
        let s = self.site_for_cursor(cursor);
        let pr = (s / 3).min(1);
        let pc = (s % 3).min(1);
        let p_idx = pr * 2 + pc;

        let bot = self.h_links[pr * 2 + pc];
        let right = self.v_links[pr * 3 + (pc + 1)];
        let top = self.h_links[(pr + 1) * 2 + pc];
        let left = self.v_links[pr * 3 + pc];
        let curl = self.plaquette_curl(pr, pc);

        crate::models::LiveEquations {
            naive_line: format!(
                "Plaquette P{p_idx} Curl:  F_xy = H{}({:+.2}) + V{}({:+.2}) − H{}({:+.2}) − V{}({:+.2})",
                pr * 2 + pc,
                bot,
                pr * 3 + pc + 1,
                right,
                (pr + 1) * 2 + pc,
                top,
                pr * 3 + pc,
                left
            ),
            covariant_line: format!(
                "Field Strength:    F_xy(P{p_idx}) = {:+.3} rad   |   Gauge-Invariant under all local twists!",
                curl
            ),
        }
    }

    fn math_deep_dive(&self, _cursor: usize) -> Vec<String> {
        let c = self.all_curls();
        vec![
            "2D LATTICE FIELD STRENGTH TENSOR F_μν (PLAQUETTE CURVATURE)".into(),
            "".into(),
            "1. Discrete Curl Around an Elementary 1×1 Square Plaquette:".into(),
            "   U_□ = U_x(r) · U_y(r+x̂) · U_x†(r+ŷ) · U_y†(r) = exp(−i a² F_xy)".into(),
            "   F_xy = Δ_x A_y − Δ_y A_x = H_bottom + V_right − H_top − V_left  (mod 2π)".into(),
            "".into(),
            "2. Why F_xy Is Strictly Gauge Invariant:".into(),
            "   Under A_link → A_link + (α_end − α_start), each corner phase +α_i and −α_i".into(),
            "   cancels around the closed 4-edge boundary (discrete Stokes' Theorem: ∮ A = ∬ F)!".into(),
            "".into(),
            "3. Current 2×2 Mesh Curvature Readout:".into(),
            format!(
                "   P2 (Top-Left)  = {:+.3} rad     |     P3 (Top-Right)    = {:+.3} rad",
                c[2], c[3]
            ),
            format!(
                "   P0 (Bot-Left)  = {:+.3} rad     |     P1 (Bot-Right)    = {:+.3} rad",
                c[0], c[1]
            ),
        ]
    }
}
