use crate::{
    lesson::GoalCondition,
    models::{GaugeModel, InspectorReadout, ModelTelemetry, TransportAnim},
    ui::ring_canvas::{site_pos, transport_pos},
};
use ratatui::{
    style::{Color, Modifier, Style},
    text::Span,
    widgets::canvas::{Context, Line as CanvasLine},
};
use std::f64::consts::PI;

/// Element of the Dihedral Group D3 (symmetries of an equilateral triangle, order 6).
/// Parameterized in normal form `g = r^rot * s^flipped`, where:
///   - `r` = 120° counter-clockwise rotation (`rot` in 0..=2)
///   - `s` = reflection across the vertical axis through the top vertex (`flipped` in bool)
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct D3 {
    /// Counter-clockwise 120° steps: 0 = 0°, 1 = 120°, 2 = 240°
    pub rot: u8,
    /// false = Front face up, true = Flipped over (reflected across vertical axis)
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

    /// Encode/decode as a single integer 0..=5 for YAML lesson definitions:
    /// 0..=2 => R0, R120, R240 (Front)
    /// 3..=5 => F0, F120, F240 (Flipped)
    pub fn from_code(code: u8) -> Self {
        Self {
            rot: code % 3,
            flipped: (code / 3) % 2 == 1,
        }
    }

    /// Group composition: apply `other` first, then `self` (self * other).
    /// Uses the non-Abelian D3 presentation relation: s * r = r^(-1) * s = r^2 * s.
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

    /// Group inverse g^(-1) such that g * g^(-1) = IDENTITY.
    pub fn inv(self) -> Self {
        if self.flipped {
            // Every reflection in D3 is its own inverse (s^2 = I)!
            self
        } else {
            Self {
                rot: (3 - self.rot) % 3,
                flipped: false,
            }
        }
    }

    /// Short human-readable label (e.g. "R120", "F240").
    pub fn label(self) -> &'static str {
        match (self.flipped, self.rot % 3) {
            (false, 0) => "R0  ",
            (false, 1) => "R120",
            (false, 2) => "R240",
            (true, 0) => "F0  ",
            (true, 1) => "F120",
            _ => "F240",
        }
    }

    /// Generator word expression in terms of `r` (rotate +120°) and `s` (flip).
    pub fn word(self) -> &'static str {
        match (self.flipped, self.rot % 3) {
            (false, 0) => "e (Identity)",
            (false, 1) => "r",
            (false, 2) => "r²",
            (true, 0) => "s",
            (true, 1) => "r·s",
            _ => "r²·s (= s·r)",
        }
    }

    /// Vertex labels `[Top, Bottom-Left, Bottom-Right]` after applying `g = r^rot * s^flipped`.
    pub fn vertices(self) -> [u8; 3] {
        // Base triangle: Top = 1, Bottom-Left = 2, Bottom-Right = 3
        let mut v = [1, 2, 3];
        // 1. Apply reflection `s` first (swaps Bottom-Left and Bottom-Right)
        if self.flipped {
            v = [v[0], v[2], v[1]];
        }
        // 2. Apply `rot` counter-clockwise 120° turns (Top -> BL -> BR -> Top)
        for _ in 0..(self.rot % 3) {
            v = [v[2], v[0], v[1]];
        }
        v
    }

    /// Number of mismatched vertices (0..=3) between two triangle orientations.
    pub fn vertex_mismatch(self, other: Self) -> usize {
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
    /// Recent generator sequence pressed in solo sandbox mode.
    pub history: Vec<&'static str>,
}

impl D3Model {
    pub fn from_codes(site_codes: &[u8], link_codes: &[u8]) -> Self {
        let initial_label = site_codes
            .first()
            .map(|&c| D3::from_code(c).label().trim())
            .unwrap_or("R0");
        Self {
            sites: site_codes.iter().map(|&c| D3::from_code(c)).collect(),
            links: link_codes.iter().map(|&c| D3::from_code(c)).collect(),
            history: vec![initial_label],
        }
    }

    fn record_history(&mut self, token: &'static str) {
        if self.history.len() >= 7 {
            self.history.remove(0);
        }
        self.history.push(token);
    }

    /// Naive vertex clashes across all neighbors (ignores link transition rules).
    fn naive_mismatch(&self) -> usize {
        let n = self.sites.len();
        if n < 2 {
            return 0;
        }
        (0..n)
            .map(|i| self.sites[i].vertex_mismatch(self.sites[(i + 1) % n]))
            .sum()
    }

    /// Covariant vertex clashes: compares transported triangle U_i * s_i with s_{i+1}.
    fn covariant_mismatch(&self) -> usize {
        let n = self.sites.len();
        if n < 2 || self.links.len() < n {
            return 0;
        }
        (0..n)
            .map(|i| {
                self.links[i]
                    .mul(self.sites[i])
                    .vertex_mismatch(self.sites[(i + 1) % n])
            })
            .sum()
    }

    /// Closed-loop holonomy W = U_{N-1} * ... * U_1 * U_0 around the ring.
    fn loop_holonomy(&self) -> D3 {
        self.links
            .iter()
            .fold(D3::IDENTITY, |acc, &u| u.mul(acc))
    }
}

/// Draw an equilateral triangle centered at `(cx, cy)` with circumradius `r` and vertex numbers.
fn draw_triangle(ctx: &mut Context, cx: f64, cy: f64, r: f64, tile: D3, color: Color, big: bool) {
    let angles = [PI / 2.0, PI / 2.0 + 2.0 * PI / 3.0, PI / 2.0 + 4.0 * PI / 3.0];
    let pts: [(f64, f64); 3] = [
        (cx + r * angles[0].cos(), cy + r * angles[0].sin()),
        (cx + r * angles[1].cos(), cy + r * angles[1].sin()),
        (cx + r * angles[2].cos(), cy + r * angles[2].sin()),
    ];

    ctx.draw(&CanvasLine { x1: pts[0].0, y1: pts[0].1, x2: pts[1].0, y2: pts[1].1, color });
    ctx.draw(&CanvasLine { x1: pts[1].0, y1: pts[1].1, x2: pts[2].0, y2: pts[2].1, color });
    ctx.draw(&CanvasLine { x1: pts[2].0, y1: pts[2].1, x2: pts[0].0, y2: pts[0].1, color });

    // Vertical symmetry axis slash when flipped so Front vs Flipped is unmistakable
    if tile.flipped {
        let mid_bottom_y = (pts[1].1 + pts[2].1) * 0.5;
        ctx.draw(&CanvasLine {
            x1: pts[0].0,
            y1: pts[0].1,
            x2: cx,
            y2: mid_bottom_y,
            color: Color::DarkGray,
        });
    }

    let v = tile.vertices();
    let num_style = Style::default().fg(Color::White).add_modifier(Modifier::BOLD);
    let pad = if big { 6.0 } else { 4.0 };
    ctx.print(pts[0].0 - 1.5, pts[0].1 + 2.0, Span::styled(format!("{}", v[0]), num_style));
    ctx.print(pts[1].0 - pad - 2.0, pts[1].1 - 4.0, Span::styled(format!("{}", v[1]), num_style));
    ctx.print(pts[2].0 + pad - 1.0, pts[2].1 - 4.0, Span::styled(format!("{}", v[2]), num_style));
}

impl GaugeModel for D3Model {
    fn len(&self) -> usize {
        self.sites.len()
    }

    /// Apply rotation generator `r` (+120° on ↑) or `r^(-1)` (-120° on ↓) to the selected element.
    fn adjust_selected(&mut self, cursor: usize, dir: i8) -> String {
        let idx = (cursor / 2) % self.len();
        let g = if dir >= 0 {
            D3::new(1, false)
        } else {
            D3::new(2, false)
        };
        if cursor % 2 == 0 || self.links.is_empty() {
            // Left-multiply by `g` so pressing `r` after `s` computes `r * s` accurately!
            self.sites[idx] = g.mul(self.sites[idx]);
        } else {
            self.links[idx] = g.mul(self.links[idx]);
        }
        let tok = if dir >= 0 { "r (+120°)" } else { "r⁻¹ (-120°)" };
        self.record_history(if dir >= 0 { "r" } else { "r⁻¹" });
        format!("Applied rotation generator {tok} -> state is now {}.", self.sites[idx].label().trim())
    }

    /// Apply reflection generator `s` (flip across vertical axis on `[x]`).
    fn secondary_action(&mut self, cursor: usize) -> Option<String> {
        let idx = (cursor / 2) % self.len();
        let s = D3::new(0, true);
        if cursor % 2 == 0 || self.links.is_empty() {
            self.sites[idx] = s.mul(self.sites[idx]);
        } else {
            self.links[idx] = s.mul(self.links[idx]);
        }
        self.record_history("s");
        Some(format!(
            "Applied flip generator s -> state is now {}.",
            self.sites[idx].label().trim()
        ))
    }

    /// True non-Abelian local gauge transformation at `site` by g = r*s (F120).
    fn local_gauge_transform(&mut self, site: usize) -> String {
        let n = self.len();
        if n < 3 || self.links.len() < n {
            return "Local gauge transforms apply once sites are connected in a ring!".into();
        }
        let prev = (site + n - 1) % n;
        let g = D3::new(1, true);
        self.sites[site] = g.mul(self.sites[site]);
        self.links[site] = self.links[site].mul(g.inv());
        self.links[prev] = g.mul(self.links[prev]);
        format!("Applied local D3 transform (F120) at Site {site}: Red clashes jumped, Green stayed invariant!")
    }

    /// Axial gauge-fix links U_0 .. U_{N-2} to IDENTITY, concentrating loop holonomy in U_{N-1}.
    fn axial_gauge_fix(&mut self) -> String {
        let n = self.len();
        if n < 3 || self.links.len() < n {
            return "Axial gauge-fixing applies on closed rings (3+ sites)!".into();
        }
        for i in 0..(n - 1) {
            let g = self.links[i].inv();
            let site = i + 1;
            self.sites[site] = g.mul(self.sites[site]);
            self.links[site] = self.links[site].mul(g.inv());
            self.links[i] = g.mul(self.links[i]);
        }
        "Gauge-fixed A0..A_{N-2} to R0 (identity)! Any loop holonomy is trapped in the final link.".into()
    }

    fn check_goal(&self, goal: &GoalCondition) -> bool {
        match *goal {
            GoalCondition::Observe => true,
            GoalCondition::D3SiteEquals { site, code } => {
                self.sites.get(site).copied() == Some(D3::from_code(code))
            }
            GoalCondition::D3PairDistinct => {
                self.sites.len() >= 2 && self.sites[0] != self.sites[1] && self.sites[0].flipped && self.sites[1].flipped
            }
            GoalCondition::D3NaiveMismatchAbove { min } => self.naive_mismatch() >= min,
            GoalCondition::D3CovariantZeroWithNaiveAbove { min_naive } => {
                self.covariant_mismatch() == 0 && self.naive_mismatch() >= min_naive
            }
            GoalCondition::D3HolonomyNonTrivial => {
                let n = self.len();
                n >= 3
                    && self.links[..n - 1].iter().all(|&u| u == D3::IDENTITY)
                    && self.loop_holonomy() != D3::IDENTITY
            }
            _ => false,
        }
    }

    fn inspect(&self, cursor: usize) -> InspectorReadout {
        let n = self.len();
        let idx = (cursor / 2) % n;
        if cursor % 2 == 0 || self.links.is_empty() {
            let tile = self.sites[idx];
            let v = tile.vertices();
            InspectorReadout {
                badge: format!("Site S{idx}"),
                is_site: true,
                primary: format!("{} = {}", tile.label().trim(), tile.word()),
                secondary: format!("• Vertices [Top:{}, BL:{}, BR:{}]", v[0], v[1], v[2]),
            }
        } else {
            let next = (idx + 1) % n;
            let rule = self.links[idx];
            InspectorReadout {
                badge: format!("Link A{idx}"),
                is_site: false,
                primary: format!("{} ({})", rule.label().trim(), rule.word()),
                secondary: format!("• S{idx}→S{next} group move"),
            }
        }
    }

    fn telemetry(&self) -> ModelTelemetry {
        let n = self.len();
        if n == 1 {
            let s = self.sites[0];
            let v = s.vertices();
            return ModelTelemetry {
                canvas_title: "D3 Triangle Sandbox — Two Generators (r, s) Build All 6 Symmetries".into(),
                controls_hint: "↑/↓ Generator r (±120° spin)  |  [x] Generator s (flip)  |  [r] Reset",
                show_tension_bars: false,
                naive_title: "",
                naive_ratio: 0.0,
                naive_label: String::new(),
                covariant_title: "",
                covariant_ratio: 0.0,
                covariant_label: String::new(),
                holonomy_summary: format!(
                    "State: {} = {}   |   Vertices: Top={}, BL={}, BR={}",
                    s.label().trim(),
                    s.word(),
                    v[0],
                    v[1],
                    v[2]
                ),
            };
        }

        if n == 2 {
            let s0 = self.sites[0];
            let s1 = self.sites[1];
            return ModelTelemetry {
                canvas_title: "D3 Side-by-Side Comparison — Test Whether Generator Order Matters".into(),
                controls_hint: "←/→ Switch S0 / S1  |  ↑/↓ Generator r (±120°)  |  [x] Generator s (flip)",
                show_tension_bars: false,
                naive_title: "",
                naive_ratio: 0.0,
                naive_label: String::new(),
                covariant_title: "",
                covariant_ratio: 0.0,
                covariant_label: String::new(),
                holonomy_summary: format!(
                    "S0: {} ({})   vs.   S1: {} ({})   |   {}",
                    s0.label().trim(),
                    s0.word(),
                    s1.label().trim(),
                    s1.word(),
                    if s0 == s1 { "SAME STATE" } else { "DIFFERENT STATES!" }
                ),
            };
        }

        let max_m = (3 * n) as f64;
        let naive = self.naive_mismatch();
        let cov = self.covariant_mismatch();
        let hol = self.loop_holonomy();
        let hv = hol.vertices();

        ModelTelemetry {
            canvas_title: "Discrete D3 Triangle Ring — Local Symmetries & Group Bridges".into(),
            controls_hint: "←/→ Select | ↑/↓ Rotate 120° | [x] Flip | [t] Transport | [g] Gauge | [f] Fix",
            show_tension_bars: true,
            naive_title: "Naive Vertex Clashes",
            naive_ratio: naive as f64 / max_m,
            naive_label: format!("{naive} / {}", 3 * n),
            covariant_title: "True Covariant Clashes (Invariant!)",
            covariant_ratio: cov as f64 / max_m,
            covariant_label: format!("{cov} / {}", 3 * n),
            holonomy_summary: format!(
                "Closed-Loop Holonomy W = {} ({})  |  Vertices [{}, {}, {}]",
                hol.label().trim(),
                hol.word(),
                hv[0],
                hv[1],
                hv[2]
            ),
        }
    }

    fn paint_canvas(&self, ctx: &mut Context, cursor: usize, transport: Option<TransportAnim>) {
        let n = self.len();

        // --- LAYOUT 1: Single Centered Triangle (Steps 1–4) ---
        if n == 1 {
            let s = self.sites[0];
            let color = if s.flipped { Color::LightCyan } else { Color::LightYellow };
            draw_triangle(ctx, 0.0, 6.0, 52.0, s, color, true);

            let face = if s.flipped { "FLIPPED FACE" } else { "FRONT FACE" };
            ctx.print(
                -28.0,
                72.0,
                Span::styled(
                    format!("{}  ({})", s.label().trim(), face),
                    Style::default().fg(color).add_modifier(Modifier::BOLD),
                ),
            );

            let trail = self.history.join(" → ");
            ctx.print(
                -52.0,
                -68.0,
                Span::styled(format!("Generator Trail: {trail}"), Style::default().fg(Color::Cyan)),
            );
            return;
        }

        // --- LAYOUT 2: Two Side-by-Side Triangles (Steps 5–6) ---
        if n == 2 {
            let sel = (cursor / 2) % 2;
            let xs = [-48.0, 48.0];
            for i in 0..2 {
                let s = self.sites[i];
                let is_sel = sel == i;
                let color = if is_sel {
                    Color::LightYellow
                } else if s.flipped {
                    Color::LightCyan
                } else {
                    Color::Yellow
                };
                draw_triangle(ctx, xs[i], 4.0, 36.0, s, color, true);

                let tag = if is_sel {
                    format!(">[S{i}: {}]<", s.label().trim())
                } else {
                    format!("S{i}: {}", s.label().trim())
                };
                ctx.print(
                    xs[i] - 18.0,
                    54.0,
                    Span::styled(
                        tag,
                        Style::default().fg(color).add_modifier(if is_sel {
                            Modifier::BOLD
                        } else {
                            Modifier::empty()
                        }),
                    ),
                );
                ctx.print(
                    xs[i] - 14.0,
                    -48.0,
                    Span::styled(s.word(), Style::default().fg(Color::DarkGray)),
                );
            }
            return;
        }

        // --- LAYOUT 3: Full Gauge Ring (3+ Sites) ---
        let sel_idx = cursor / 2;
        let sel_is_site = cursor % 2 == 0;

        for i in 0..n {
            let next = (i + 1) % n;
            let (x0, y0) = site_pos(i, n);
            let (x1, y1) = site_pos(next, n);
            let is_sel = !sel_is_site && sel_idx == i;
            let color = if is_sel { Color::LightMagenta } else { Color::Magenta };

            ctx.draw(&CanvasLine { x1: x0, y1: y0, x2: x1, y2: y1, color });

            let mx = (x0 + x1) * 0.5;
            let my = (y0 + y1) * 0.5;
            let out_len = (mx * mx + my * my).sqrt().max(1.0);
            let u = self.links[i];
            let lbl = if is_sel {
                format!(">A{i}:{}<", u.label().trim())
            } else {
                format!("A{i}:{}", u.label().trim())
            };
            ctx.print(
                mx + (mx / out_len) * 14.0 - 11.0,
                my + (my / out_len) * 10.0,
                Span::styled(lbl, Style::default().fg(color)),
            );
        }

        for i in 0..n {
            let (cx, cy) = site_pos(i, n);
            let is_sel = sel_is_site && sel_idx == i;
            let s = self.sites[i];
            let color = if is_sel {
                Color::LightYellow
            } else if s.flipped {
                Color::LightCyan
            } else {
                Color::Yellow
            };
            draw_triangle(ctx, cx, cy, 18.0, s, color, false);

            let tag = if is_sel {
                format!(">[S{i}:{}]<", s.label().trim())
            } else {
                format!("S{i}:{}", s.label().trim())
            };
            let ly = if cy >= 0.0 { cy + 24.0 } else { cy - 22.0 };
            ctx.print(
                cx - 13.0,
                ly,
                Span::styled(
                    tag,
                    Style::default().fg(color).add_modifier(if is_sel {
                        Modifier::BOLD
                    } else {
                        Modifier::empty()
                    }),
                ),
            );
        }

        if let Some(anim) = transport {
            let i = anim.from_site % n;
            let next = (i + 1) % n;
            let (gx, gy) = transport_pos(i, n, anim.progress);
            let shown = if anim.progress < 0.5 {
                self.sites[i]
            } else {
                self.links[i].mul(self.sites[i])
            };
            draw_triangle(ctx, gx, gy, 14.0, shown, Color::LightCyan, false);

            if anim.progress >= 0.75 {
                let (x1, y1) = site_pos(next, n);
                let clashes = self.links[i]
                    .mul(self.sites[i])
                    .vertex_mismatch(self.sites[next]);
                let (msg, col) = if clashes == 0 {
                    ("0 CLASHES!", Color::LightGreen)
                } else {
                    ("CLASH!", Color::LightRed)
                };
                ctx.print(
                    x1 - 14.0,
                    y1 + 28.0,
                    Span::styled(msg, Style::default().fg(col).add_modifier(Modifier::BOLD)),
                );
            }
        }
    }

    fn live_equations(&self, cursor: usize) -> crate::models::LiveEquations {
        let n = self.len();
        if n < 3 || self.links.len() < n {
            let s0 = self.sites[0];
            let cmp = if n >= 2 {
                format!(
                    "S0 = {} ({})   vs.   S1 = {} ({})",
                    s0.label().trim(),
                    s0.word(),
                    self.sites[1].label().trim(),
                    self.sites[1].word()
                )
            } else {
                format!("Current element: {} = {}   |   Vertices: {:?}", s0.label().trim(), s0.word(), s0.vertices())
            };
            return crate::models::LiveEquations {
                naive_line: "Group Presentation:  D₃ = ⟨ r, s | r³ = e,  s² = e,  s·r = r²·s ⟩".into(),
                covariant_line: cmp,
            };
        }
        let i = (cursor / 2) % n;
        let next = (i + 1) % n;
        let s_i = self.sites[i];
        let s_next = self.sites[next];
        let u_i = self.links[i];
        let transported = u_i.mul(s_i);
        let raw_c = s_i.vertex_mismatch(s_next);
        let cov_c = transported.vertex_mismatch(s_next);

        crate::models::LiveEquations {
            naive_line: format!(
                "Naive (Red):     s{i} vs s{next}     = {} vs {}  → {raw_c} vertex clashes",
                s_i.label().trim(),
                s_next.label().trim()
            ),
            covariant_line: format!(
                "Covariant (Grn): U{i}·s{i} vs s{next} = {}·{} (={}) vs {}  → {cov_c} clashes!",
                u_i.label().trim(),
                s_i.label().trim(),
                transported.label().trim(),
                s_next.label().trim()
            ),
        }
    }

    fn math_deep_dive(&self, cursor: usize) -> Vec<String> {
        let elems = [
            D3::from_code(0),
            D3::from_code(1),
            D3::from_code(2),
            D3::from_code(3),
            D3::from_code(4),
            D3::from_code(5),
        ];
        let active = self.sites[(cursor / 2) % self.len()];
        let mut lines = vec![
            "DIHEDRAL GROUP D₃ — CAYLEY MULTIPLICATION TABLE (row · col)".into(),
            "Notice table is NOT symmetric across diagonal: r·s = F240 ≠ s·r = F120 (Non-Abelian!)".into(),
            "".into(),
            "  row\\col |   R0     R120   R240   F0     F120   F240".into(),
            " ---------+-------------------------------------------".into(),
        ];
        for r in elems {
            let row_str: Vec<String> = elems
                .iter()
                .map(|&c| format!("{:<6}", r.mul(c).label().trim()))
                .collect();
            let mark = if r == active { ">" } else { " " };
            lines.push(format!("{mark} {:<7} | {}", r.label().trim(), row_str.join(" ")));
        }
        lines.push("".into());
        lines.push("Generator Laws:  r = +120° spin,  s = flip,  r³ = s² = R0,  s·r = r²·s".into());
        lines
    }
}
