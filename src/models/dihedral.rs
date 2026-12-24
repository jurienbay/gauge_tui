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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct D4 {
    /// Quarter-turns counter-clockwise: 0 = 0°, 1 = 90°, 2 = 180°, 3 = 270°
    pub rot: u8,
    /// false = Front face up, true = Flipped over (reflected across vertical axis)
    pub flipped: bool,
}

impl D4 {
    pub const IDENTITY: Self = Self {
        rot: 0,
        flipped: false,
    };

    pub fn new(rot: u8, flipped: bool) -> Self {
        Self {
            rot: rot % 4,
            flipped,
        }
    }

    /// Encode/decode as a single integer 0..=7 for clean YAML lesson definitions:
    /// 0..=3 => R0, R90, R180, R270 (Front)
    /// 4..=7 => F0, F90, F180, F270 (Flipped)
    pub fn from_code(code: u8) -> Self {
        Self {
            rot: code % 4,
            flipped: (code / 4) % 2 == 1,
        }
    }

    /// Group composition: apply `other` first, then `self` (self * other).
    /// Uses the non-Abelian D4 relation: flip * rot = rot^(-1) * flip.
    pub fn mul(self, other: Self) -> Self {
        let r = if self.flipped {
            (self.rot + 4 - (other.rot % 4)) % 4
        } else {
            (self.rot + other.rot) % 4
        };
        Self {
            rot: r,
            flipped: self.flipped ^ other.flipped,
        }
    }

    /// Group inverse g^(-1) such that g * g^(-1) = IDENTITY.
    pub fn inv(self) -> Self {
        if self.flipped {
            // Reflections in D4 are their own inverses!
            self
        } else {
            Self {
                rot: (4 - self.rot) % 4,
                flipped: false,
            }
        }
    }

    /// Short human-readable label (e.g. "R90 ", "F180").
    pub fn label(self) -> &'static str {
        match (self.flipped, self.rot % 4) {
            (false, 0) => "R0  ",
            (false, 1) => "R90 ",
            (false, 2) => "R180",
            (false, 3) => "R270",
            (true, 0) => "F0  ",
            (true, 1) => "F90 ",
            (true, 2) => "F180",
            _ => "F270",
        }
    }

    /// Visual 2x2 corner grid [top-left, top-right, bottom-left, bottom-right]
    /// showing where corners 1, 2, 3, 4 land after applying this D4 symmetry.
    pub fn corners(self) -> [u8; 4] {
        // Base square: TL=1, TR=2, BR=3, BL=4
        let mut c = [1, 2, 3, 4];
        // Rotate counter-clockwise `rot` times
        for _ in 0..(self.rot % 4) {
            c = [c[1], c[2], c[3], c[0]];
        }
        // Horizontal reflection swaps left & right columns
        if self.flipped {
            c = [c[1], c[0], c[3], c[2]];
        }
        // Return in reading order: [TL, TR, BL, BR]
        [c[0], c[1], c[3], c[2]]
    }

    /// Number of mismatched corners (0..=4) between two square orientations.
    pub fn corner_mismatch(self, other: Self) -> usize {
        self.corners()
            .iter()
            .zip(other.corners())
            .filter(|(a, b)| *a != b)
            .count()
    }
}

pub struct DihedralModel {
    pub sites: Vec<D4>,
    pub links: Vec<D4>,
}

impl DihedralModel {
    pub fn from_codes(site_codes: &[u8], link_codes: &[u8]) -> Self {
        Self {
            sites: site_codes.iter().map(|&c| D4::from_code(c)).collect(),
            links: link_codes.iter().map(|&c| D4::from_code(c)).collect(),
        }
    }

    /// Naive corner mismatches across all neighbors (ignores link transition rules).
    fn naive_mismatch(&self) -> usize {
        let n = self.sites.len();
        (0..n)
            .map(|i| self.sites[i].corner_mismatch(self.sites[(i + 1) % n]))
            .sum()
    }

    /// Covariant corner mismatches: compares transported square U_i * s_i with s_{i+1}.
    fn covariant_mismatch(&self) -> usize {
        let n = self.sites.len();
        (0..n)
            .map(|i| {
                self.links[i]
                    .mul(self.sites[i])
                    .corner_mismatch(self.sites[(i + 1) % n])
            })
            .sum()
    }

    /// Closed-loop holonomy W = U_{N-1} * ... * U_1 * U_0 around the ring.
    fn loop_holonomy(&self) -> D4 {
        self.links
            .iter()
            .fold(D4::IDENTITY, |acc, &u| u.mul(acc))
    }
}

impl GaugeModel for DihedralModel {
    fn len(&self) -> usize {
        self.sites.len()
    }

    /// Rotate a single site or link by +90° or -90°.
    fn adjust_selected(&mut self, cursor: usize, dir: i8) -> String {
        let idx = cursor / 2;
        let step = if dir >= 0 { 1 } else { 3 };
        if cursor % 2 == 0 {
            self.sites[idx].rot = (self.sites[idx].rot + step) % 4;
        } else {
            self.links[idx].rot = (self.links[idx].rot + step) % 4;
        }
        let deg = if dir >= 0 { "+90°" } else { "-90°" };
        format!("Rotated selected tile {deg}. Watch corner labels rearrange!")
    }

    /// Flip (reflect) the selected site or link tile over (`Front` <-> `Flipped`).
    fn secondary_action(&mut self, cursor: usize) -> Option<String> {
        let idx = cursor / 2;
        if cursor % 2 == 0 {
            self.sites[idx].flipped = !self.sites[idx].flipped;
        } else {
            self.links[idx].flipped = !self.links[idx].flipped;
        }
        Some("Flipped tile over! Try rotating before vs. after flipping to see non-Abelian order.".into())
    }

    /// True non-Abelian local gauge transformation at `site` by group element g = F90:
    ///   s_i     -> g * s_i
    ///   U_i     -> U_i * g^(-1)   (outgoing link from i to i+1)
    ///   U_{i-1} -> g * U_{i-1}    (incoming link from i-1 to i)
    fn local_gauge_transform(&mut self, site: usize) -> String {
        let n = self.len();
        let prev = (site + n - 1) % n;
        let g = D4::new(1, true);
        self.sites[site] = g.mul(self.sites[site]);
        self.links[site] = self.links[site].mul(g.inv());
        self.links[prev] = g.mul(self.links[prev]);
        format!("Applied local D4 transform (F90) at Site {site}: Red clashes jumped, Green stayed invariant!")
    }

    /// Axial gauge-fix links U_0 .. U_{N-2} to IDENTITY, concentrating loop holonomy in U_{N-1}.
    fn axial_gauge_fix(&mut self) -> String {
        for i in 0..(self.len() - 1) {
            let g = self.links[i].inv();
            let prev = i;
            let site = i + 1;
            self.sites[site] = g.mul(self.sites[site]);
            self.links[site] = self.links[site].mul(g.inv());
            self.links[prev] = g.mul(self.links[prev]);
        }
        "Gauge-fixed A0..A4 to R0 (identity)! Any loop holonomy is trapped in A5.".into()
    }

    fn check_goal(&self, goal: &GoalCondition) -> bool {
        match *goal {
            GoalCondition::Observe => true,
            GoalCondition::D4NaiveMismatchAbove { min } => self.naive_mismatch() >= min,
            GoalCondition::D4CovariantZeroWithNaiveAbove { min_naive } => {
                self.covariant_mismatch() == 0 && self.naive_mismatch() >= min_naive
            }
            GoalCondition::D4HolonomyNonTrivial => {
                let n = self.len();
                let prefix_id = self.links[..n - 1].iter().all(|&u| u == D4::IDENTITY);
                prefix_id && self.loop_holonomy() != D4::IDENTITY
            }
            _ => false,
        }
    }

    fn inspect(&self, cursor: usize) -> InspectorReadout {
        let n = self.len();
        let idx = cursor / 2;
        let next = (idx + 1) % n;
        if cursor % 2 == 0 {
            let tile = self.sites[idx];
            let c = tile.corners();
            let face = if tile.flipped { "Flipped" } else { "Front" };
            InspectorReadout {
                badge: format!("Site S{idx}"),
                is_site: true,
                primary: format!("{} ({face})", tile.label().trim()),
                secondary: format!("• [{}{}/{}{}]", c[0], c[1], c[2], c[3]),
            }
        } else {
            let rule = self.links[idx];
            let face = if rule.flipped { "Rot+Flip" } else { "Pure Rot" };
            InspectorReadout {
                badge: format!("Link A{idx}"),
                is_site: false,
                primary: format!("{} ({face})", rule.label().trim()),
                secondary: format!("• S{idx}→S{next} rule"),
            }
        }
    }

    fn telemetry(&self) -> ModelTelemetry {
        let n = self.len();
        let max_m = (4 * n) as f64;
        let naive = self.naive_mismatch();
        let cov = self.covariant_mismatch();
        let hol = self.loop_holonomy();
        let hc = hol.corners();

        ModelTelemetry {
            canvas_title: "Discrete D4 Square Ring — Watch Square Corners Rotate & Flip".into(),
            controls_hint: "←/→ Select | ↑/↓ Rotate 90° | [x] Flip | [t] Transport | [g] Gauge | [f] Fix",
            naive_title: "Naive Corner Clashes",
            show_tension_bars: true,
            naive_ratio: naive as f64 / max_m,
            naive_label: format!("{naive} / {}", 4 * n),
            covariant_title: "True Covariant Clashes (Invariant!)",
            covariant_ratio: cov as f64 / max_m,
            covariant_label: format!("{cov} / {}", 4 * n),
            holonomy_summary: format!(
                "Closed-Loop Holonomy W = A5·..·A0 = {}  (corners [{}{}/{}{}])  |  R=Front, F=Flipped",
                hol.label().trim(),
                hc[0],
                hc[1],
                hc[2],
                hc[3]
            ),
        }
    }

    fn paint_canvas(&self, ctx: &mut Context, cursor: usize, transport: Option<TransportAnim>) {
        let n = self.len();
        let half_box = 15.0;
        let sel_idx = cursor / 2;
        let sel_is_site = cursor % 2 == 0;

        // 1. Links connecting squares around the circle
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
                Span::styled(
                    lbl,
                    Style::default().fg(color).add_modifier(if is_sel {
                        Modifier::BOLD
                    } else {
                        Modifier::empty()
                    }),
                ),
            );
        }

        // 2. Physical 2D Squares with Labeled Corners at Each Site
        for i in 0..n {
            let (cx, cy) = site_pos(i, n);
            let is_sel = sel_is_site && sel_idx == i;
            let s = self.sites[i];
            let c = s.corners();

            let border_color = if is_sel {
                Color::LightYellow
            } else if s.flipped {
                Color::LightCyan
            } else {
                Color::Yellow
            };

            let (l, r, t, b) = (cx - half_box, cx + half_box, cy + half_box, cy - half_box);
            ctx.draw(&CanvasLine { x1: l, y1: t, x2: r, y2: t, color: border_color });
            ctx.draw(&CanvasLine { x1: r, y1: t, x2: r, y2: b, color: border_color });
            ctx.draw(&CanvasLine { x1: r, y1: b, x2: l, y2: b, color: border_color });
            ctx.draw(&CanvasLine { x1: l, y1: b, x2: l, y2: t, color: border_color });

            // Diagonal slash when flipped so Front vs Flip is instantly obvious visually
            if s.flipped {
                ctx.draw(&CanvasLine { x1: l, y1: b, x2: r, y2: t, color: Color::DarkGray });
            }

            // Corner numbers [TL, TR, BL, BR]
            let num_style = Style::default().fg(Color::White).add_modifier(Modifier::BOLD);
            ctx.print(l + 3.0, t - 6.0, Span::styled(format!("{}", c[0]), num_style));
            ctx.print(r - 6.0, t - 6.0, Span::styled(format!("{}", c[1]), num_style));
            ctx.print(l + 3.0, b + 2.0, Span::styled(format!("{}", c[2]), num_style));
            ctx.print(r - 6.0, b + 2.0, Span::styled(format!("{}", c[3]), num_style));

            let tag = if is_sel {
                format!(">[S{i}:{}]<", s.label().trim())
            } else {
                format!("S{i}:{}", s.label().trim())
            };
            let ly = if cy >= 0.0 { t + 5.0 } else { b - 8.0 };
            ctx.print(
                cx - 13.0,
                ly,
                Span::styled(
                    tag,
                    Style::default().fg(border_color).add_modifier(if is_sel {
                        Modifier::BOLD
                    } else {
                        Modifier::empty()
                    }),
                ),
            );
        }

        // 3. Parallel Transport Ghost Square ([t] key)
        if let Some(anim) = transport {
            let i = anim.from_site % n;
            let next = (i + 1) % n;
            let (gx, gy) = transport_pos(i, n, anim.progress);
            // Before midpoint show original square S_i; after midpoint show transformed U_i * S_i
            let shown_tile = if anim.progress < 0.5 {
                self.sites[i]
            } else {
                self.links[i].mul(self.sites[i])
            };
            let gc = shown_tile.corners();
            let r_box = half_box - 2.5;
            let (gl, gr, gt, gb) = (gx - r_box, gx + r_box, gy + r_box, gy - r_box);

            ctx.draw(&CanvasLine { x1: gl, y1: gt, x2: gr, y2: gt, color: Color::LightCyan });
            ctx.draw(&CanvasLine { x1: gr, y1: gt, x2: gr, y2: gb, color: Color::LightCyan });
            ctx.draw(&CanvasLine { x1: gr, y1: gb, x2: gl, y2: gb, color: Color::LightCyan });
            ctx.draw(&CanvasLine { x1: gl, y1: gb, x2: gl, y2: gt, color: Color::LightCyan });

            let g_style = Style::default().fg(Color::LightCyan).add_modifier(Modifier::BOLD);
            ctx.print(gl + 2.0, gt - 5.0, Span::styled(format!("{}", gc[0]), g_style));
            ctx.print(gr - 5.0, gt - 5.0, Span::styled(format!("{}", gc[1]), g_style));
            ctx.print(gl + 2.0, gb + 1.0, Span::styled(format!("{}", gc[2]), g_style));
            ctx.print(gr - 5.0, gb + 1.0, Span::styled(format!("{}", gc[3]), g_style));

            if anim.progress >= 0.75 {
                let (x1, y1) = site_pos(next, n);
                let clashes = self.links[i]
                    .mul(self.sites[i])
                    .corner_mismatch(self.sites[next]);
                let (msg, col) = if clashes == 0 {
                    ("0 CLASHES!", Color::LightGreen)
                } else {
                    ("CLASH!", Color::LightRed)
                };
                ctx.print(
                    x1 - 14.0,
                    y1 + half_box + 12.0,
                    Span::styled(msg, Style::default().fg(col).add_modifier(Modifier::BOLD)),
                );
            }
        }
    }

    fn live_equations(&self, cursor: usize) -> crate::models::LiveEquations {
        let n = self.len();
        let i = (cursor / 2) % n;
        let next = (i + 1) % n;
        let s_i = self.sites[i];
        let s_next = self.sites[next];
        let u_i = self.links[i];
        let transported = u_i.mul(s_i);
        let raw_c = s_i.corner_mismatch(s_next);
        let cov_c = transported.corner_mismatch(s_next);

        crate::models::LiveEquations {
            naive_line: format!(
                "Naive (Red):     s{i} vs s{next}     = {} vs {}  → {raw_c} corner clashes",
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
        let idx = (cursor / 2) % self.len();
        let s = self.sites[idx];
        let u = self.links[idx];
        let prod = u.mul(s);
        vec![
            "DIHEDRAL GROUP D₄ — SQUARE SYMMETRY ALGEBRA (Order 8)".into(),
            "".into(),
            "1. Presentation:  D₄ = ⟨ r, s | r⁴ = e,  s² = e,  s·r = r³·s ⟩".into(),
            "   • r = +90° rotation (4 elements: R0, R90, R180, R270)".into(),
            "   • s = horizontal reflection (4 elements: F0, F90, F180, F270)".into(),
            "".into(),
            "2. Local Gauge Transformation Law at Site i:".into(),
            "   s_i  →  g · s_i".into(),
            "   U_i  →  U_i · g⁻¹     (outgoing link right-multiplies by g⁻¹)".into(),
            "   U_{i-1} → g · U_{i-1} (incoming link left-multiplies by g)".into(),
            "".into(),
            format!(
                "3. Live Check at Edge A{idx}:  U{idx} · s{idx} = {} · {} = {}  (corners {:?})",
                u.label().trim(),
                s.label().trim(),
                prod.label().trim(),
                prod.corners()
            ),
        ]
    }
}
