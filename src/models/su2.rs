use crate::{
    lesson::GoalCondition,
    math::Complex,
    models::{GaugeModel, InspectorReadout, ModelTelemetry, TransportAnim},
    ui::ring_canvas::{site_pos, transport_pos, trimmed_link_segment, SITE_RADIUS},
};
use ratatui::{
    style::{Color, Modifier, Style},
    text::Span,
    widgets::canvas::{Circle, Context, Line as CanvasLine},
};
use std::f64::consts::PI;

/// 2-component complex spinor |psi> = [up, down]^T normalized so |up|^2 + |down|^2 = 1.
#[derive(Clone, Copy, Debug)]
pub struct Spinor {
    pub up: Complex,
    pub down: Complex,
}

impl Spinor {
    pub fn spin_up() -> Self {
        Self {
            up: Complex { re: 1.0, im: 0.0 },
            down: Complex { re: 0.0, im: 0.0 },
        }
    }

    /// Construct from Bloch sphere angles (theta from +Z pole, phi azimuth around Z):
    /// |psi> = [cos(theta/2), e^(i*phi) sin(theta/2)]^T
    pub fn from_bloch(theta: f64, phi: f64) -> Self {
        Self {
            up: Complex::from_polar((0.5 * theta).cos(), 0.0),
            down: Complex::from_polar((0.5 * theta).sin(), phi),
        }
    }

    /// Bloch expectation vector <psi| sigma |psi> = (nx, ny, nz) in [-1, 1]^3.
    pub fn bloch_vector(self) -> (f64, f64, f64) {
        // <sigma_x> = 2 Re(up^* * down)
        let nx = 2.0 * (self.up.re * self.down.re + self.up.im * self.down.im);
        // <sigma_y> = 2 Im(up^* * down)
        let ny = 2.0 * (self.up.re * self.down.im - self.up.im * self.down.re);
        // <sigma_z> = |up|^2 - |down|^2
        let nz = self.up.norm_sq() - self.down.norm_sq();
        (nx, ny, nz)
    }

    /// Gauge-invariant norm squared ||psi_a - psi_b||^2 = |up_a - up_b|^2 + |down_a - down_b|^2.
    pub fn dist_sq(self, other: Self) -> f64 {
        self.up.sub(other.up).norm_sq() + self.down.sub(other.down).norm_sq()
    }
}

/// 2x2 Special Unitary matrix U in SU(2), stored as U = q0*I - i*(q1*sigma_x + q2*sigma_y + q3*sigma_z).
#[derive(Clone, Copy, Debug)]
pub struct Su2 {
    pub q0: f64,
    pub q1: f64,
    pub q2: f64,
    pub q3: f64,
}

impl Su2 {
    pub const IDENTITY: Self = Self {
        q0: 1.0,
        q1: 0.0,
        q2: 0.0,
        q3: 0.0,
    };

    pub fn normalize(self) -> Self {
        let n = (self.q0 * self.q0 + self.q1 * self.q1 + self.q2 * self.q2 + self.q3 * self.q3)
            .sqrt()
            .max(1e-12);
        Self {
            q0: self.q0 / n,
            q1: self.q1 / n,
            q2: self.q2 / n,
            q3: self.q3 / n,
        }
    }

    /// Rotation by `angle` radians around axis (0=X, 1=Y, 2=Z):
    /// U = cos(angle/2) I - i sin(angle/2) sigma_axis
    pub fn rot_axis(axis: u8, angle: f64) -> Self {
        let c = (0.5 * angle).cos();
        let s = (0.5 * angle).sin();
        match axis % 3 {
            0 => Self { q0: c, q1: s, q2: 0.0, q3: 0.0 },
            1 => Self { q0: c, q1: 0.0, q2: s, q3: 0.0 },
            _ => Self { q0: c, q1: 0.0, q2: 0.0, q3: s },
        }
    }

    /// Decode compact YAML integer code into an SU(2) generator step:
    /// 0 => I, 1 => Rx(+pi/2), 2 => Ry(+pi/2), 3 => Rz(+pi/2), 4 => Rx(pi), 5 => Ry(pi)
    pub fn from_code(code: u8) -> Self {
        match code {
            0 => Self::IDENTITY,
            1 => Self::rot_axis(0, PI / 2.0),
            2 => Self::rot_axis(1, PI / 2.0),
            3 => Self::rot_axis(2, PI / 2.0),
            4 => Self::rot_axis(0, PI),
            5 => Self::rot_axis(1, PI),
            _ => Self::rot_axis(2, PI),
        }
    }

    /// Non-Abelian 2x2 unitary matrix multiplication: self * other.
    /// Uses (-i sigma_j)(-i sigma_k) = -delta_jk I + eps_jkl (-i sigma_l).
    pub fn mul(self, b: Self) -> Self {
        Self {
            q0: self.q0 * b.q0 - self.q1 * b.q1 - self.q2 * b.q2 - self.q3 * b.q3,
            q1: self.q0 * b.q1 + self.q1 * b.q0 - self.q2 * b.q3 + self.q3 * b.q2,
            q2: self.q0 * b.q2 + self.q1 * b.q3 + self.q2 * b.q0 - self.q3 * b.q1,
            q3: self.q0 * b.q3 - self.q1 * b.q2 + self.q2 * b.q1 + self.q3 * b.q0,
        }
        .normalize()
    }

    /// Hermitian conjugate U^\dagger = U^(-1).
    pub fn dagger(self) -> Self {
        Self {
            q0: self.q0,
            q1: -self.q1,
            q2: -self.q2,
            q3: -self.q3,
        }
    }

    /// Action of 2x2 unitary matrix U = [[q0 - i*q3, -q2 - i*q1], [q2 - i*q1, q0 + i*q3]] on |psi>.
    pub fn act(self, psi: Spinor) -> Spinor {
        let u00 = Complex { re: self.q0, im: -self.q3 };
        let u01 = Complex { re: -self.q2, im: -self.q1 };
        let u10 = Complex { re: self.q2, im: -self.q1 };
        let u11 = Complex { re: self.q0, im: self.q3 };

        let up_a = u00.mul(psi.up);
        let up_b = u01.mul(psi.down);
        let dn_a = u10.mul(psi.up);
        let dn_b = u11.mul(psi.down);

        Spinor {
            up: Complex { re: up_a.re + up_b.re, im: up_a.im + up_b.im },
            down: Complex { re: dn_a.re + dn_b.re, im: dn_a.im + dn_b.im },
        }
    }

    /// Rotation angle in [0, 2*pi] and dominant axis label ("I ", "Rx", "Ry", "Rz", "SU2").
    pub fn summary(self) -> (&'static str, f64) {
        let sin_half = (self.q1 * self.q1 + self.q2 * self.q2 + self.q3 * self.q3).sqrt();
        let angle = 2.0 * sin_half.atan2(self.q0.abs());
        if angle < 0.04 {
            return ("I  ", 0.0);
        }
        let label = if self.q1.abs() > 0.92 * sin_half {
            "Rx "
        } else if self.q2.abs() > 0.92 * sin_half {
            "Ry "
        } else if self.q3.abs() > 0.92 * sin_half {
            "Rz "
        } else {
            "SU2"
        };
        (label, angle)
    }

    /// Gauge-invariant Wilson loop trace: (1/2) Tr(W) = q0 in [-1, 1].
    /// Equals +1 for trivial holonomy (W = +I) and -1 for a 2*pi spinor flip (W = -I)!
    pub fn half_trace(self) -> f64 {
        self.q0
    }
}

pub struct Su2Model {
    pub sites: Vec<Spinor>,
    pub links: Vec<Su2>,
    /// Active Pauli generator axis selected for manual tweaks (0=X, 1=Y, 2=Z).
    pub active_axis: u8,
}

impl Su2Model {
    /// Build from YAML codes:
    /// site_codes: 0 => |up>, 1 => |down>, 2 => |+x>, 3 => |+y>, 4 => tilted
    /// link_codes: 0 => I, 1 => Rx(pi/2), 2 => Ry(pi/2), 3 => Rz(pi/2), 4 => Rx(pi), 5 => Ry(pi)
    pub fn from_codes(site_codes: &[u8], link_codes: &[u8]) -> Self {
        let sites = site_codes
            .iter()
            .map(|&c| match c {
                0 => Spinor::spin_up(),
                1 => Spinor::from_bloch(PI, 0.0),
                2 => Spinor::from_bloch(PI / 2.0, 0.0),
                3 => Spinor::from_bloch(PI / 2.0, PI / 2.0),
                _ => Spinor::from_bloch(0.9, 0.4),
            })
            .collect();
        let links = link_codes.iter().map(|&c| Su2::from_code(c)).collect();
        Self {
            sites,
            links,
            active_axis: 0,
        }
    }

    fn axis_name(&self) -> &'static str {
        match self.active_axis % 3 {
            0 => "σ_x (X)",
            1 => "σ_y (Y)",
            _ => "σ_z (Z)",
        }
    }

    /// Naive spinor tension: sum ||psi_{i+1} - psi_i||^2 (breaks under local SU(2) rotations).
    fn naive_tension(&self) -> f64 {
        let n = self.len();
        (0..n)
            .map(|i| self.sites[(i + 1) % n].dist_sq(self.sites[i]))
            .sum()
    }

    /// Covariant spinor tension: sum ||psi_{i+1} - U_i * psi_i||^2 (100% SU(2) gauge invariant!).
    fn covariant_tension(&self) -> f64 {
        let n = self.len();
        (0..n)
            .map(|i| {
                let transported = self.links[i].act(self.sites[i]);
                self.sites[(i + 1) % n].dist_sq(transported)
            })
            .sum()
    }

    /// Closed-loop Wilson holonomy matrix W = U_{N-1} * ... * U_1 * U_0 in SU(2).
    fn loop_holonomy(&self) -> Su2 {
        self.links
            .iter()
            .fold(Su2::IDENTITY, |acc, &u| u.mul(acc))
    }
}

impl GaugeModel for Su2Model {
    fn len(&self) -> usize {
        self.sites.len()
    }

    /// Rotate selected site spinor or link matrix around `active_axis` by ±0.45 rad (±26°).
    fn adjust_selected(&mut self, cursor: usize, dir: i8) -> String {
        let idx = cursor / 2;
        let delta = if dir >= 0 { 0.45 } else { -0.45 };
        let rot = Su2::rot_axis(self.active_axis, delta);
        if cursor % 2 == 0 {
            self.sites[idx] = rot.act(self.sites[idx]);
        } else {
            self.links[idx] = rot.mul(self.links[idx]);
        }
        let sign = if dir >= 0 { "+26°" } else { "-26°" };
        format!("Rotated selected SU(2) element around {} ({sign}).", self.axis_name())
    }

    /// Cycle active Pauli generator axis (σ_x -> σ_y -> σ_z).
    fn secondary_action(&mut self, _cursor: usize) -> Option<String> {
        self.active_axis = (self.active_axis + 1) % 3;
        Some(format!(
            "Switched active Pauli generator to {} — try rotating around different axes!",
            self.axis_name()
        ))
    }

    /// Non-Abelian local SU(2) gauge transformation at `site` by G = Ry(90°):
    ///   psi_i   -> G * psi_i
    ///   U_i     -> U_i * G^\dagger
    ///   U_{i-1} -> G * U_{i-1}
    fn local_gauge_transform(&mut self, site: usize) -> String {
        let n = self.len();
        let prev = (site + n - 1) % n;
        let g = Su2::rot_axis(1, PI / 2.0);
        self.sites[site] = g.act(self.sites[site]);
        self.links[site] = self.links[site].mul(g.dagger());
        self.links[prev] = g.mul(self.links[prev]);
        format!("Applied local 2×2 SU(2) rotation Ry(90°) at Site {site}: Green tension stayed invariant!")
    }

    /// Axial gauge-fix links U_0 .. U_{N-2} to I, concentrating non-Abelian holonomy onto U_{N-1}.
    fn axial_gauge_fix(&mut self) -> String {
        for i in 0..(self.len() - 1) {
            let g = self.links[i].dagger();
            let site = i + 1;
            self.sites[site] = g.act(self.sites[site]);
            self.links[site] = self.links[site].mul(g.dagger());
            self.links[i] = g.mul(self.links[i]);
        }
        "Gauge-fixed A0..A4 to 2×2 identity I! Non-Abelian loop holonomy is trapped in A5.".into()
    }

    fn check_goal(&self, goal: &GoalCondition) -> bool {
        match *goal {
            GoalCondition::Observe => true,
            GoalCondition::Su2NaiveBreaksCovariant { min_diff } => {
                (self.naive_tension() - self.covariant_tension()).abs() >= min_diff
            }
            GoalCondition::Su2CovariantBelow { max } => self.covariant_tension() <= max,
            GoalCondition::Su2WilsonTraceBelow { max_half_trace } => {
                self.loop_holonomy().half_trace() <= max_half_trace
            }
            _ => false,
        }
    }

    fn inspect(&self, cursor: usize) -> InspectorReadout {
        let n = self.len();
        let idx = cursor / 2;
        let next = (idx + 1) % n;
        if cursor % 2 == 0 {
            let sp = self.sites[idx];
            let (bx, by, bz) = sp.bloch_vector();
            InspectorReadout {
                badge: format!("Site S{idx}"),
                is_site: true,
                primary: format!("↑{:.0}% ↓{:.0}%", sp.up.norm_sq() * 100.0, sp.down.norm_sq() * 100.0),
                secondary: format!("• Bloch ({:+.1},{:+.1},{:+.1})", bx, by, bz),
            }
        } else {
            let (lbl, ang) = self.links[idx].summary();
            InspectorReadout {
                badge: format!("Link A{idx}"),
                is_site: false,
                primary: format!("{} {:.0}°", lbl.trim(), ang.to_degrees()),
                secondary: format!("• S{idx}→S{next} 2×2 SU(2)"),
            }
        }
    }

    fn telemetry(&self) -> ModelTelemetry {
        let n = self.len();
        let max_e = 4.0 * n as f64;
        let naive = self.naive_tension();
        let cov = self.covariant_tension();
        let hol = self.loop_holonomy();
        let (hol_lbl, hol_ang) = hol.summary();

        ModelTelemetry {
            canvas_title: format!(
                "SU(2) Spinor Ring — Active Generator: {} ([x] Switch Axis)",
                self.axis_name()
            ),
            controls_hint: "←/→ Select | ↑/↓ Rotate | [x] Switch Pauli Axis | [t] Transport | [g] Gauge | [f] Fix",
            naive_title: "Naive Spinor Tension (Fooled!)",
            show_tension_bars: true,
            naive_ratio: naive / max_e,
            naive_label: format!("{naive:.3}"),
            covariant_title: "True Covariant Tension (SU(2) Invariant!)",
            covariant_ratio: cov / max_e,
            covariant_label: format!("{cov:.3}"),
            holonomy_summary: format!(
                "Wilson Loop W ≈ {} ({:.0}°)  |  Gauge-Invariant ½Tr(W) = {:+.3}  (+1 = I, -1 = -I spinor flip)",
                hol_lbl.trim(),
                hol_ang.to_degrees(),
                hol.half_trace()
            ),
        }
    }

    fn paint_canvas(&self, ctx: &mut Context, cursor: usize, transport: Option<TransportAnim>) {
        let n = self.len();
        let sel_idx = cursor / 2;
        let sel_is_site = cursor % 2 == 0;
        let half_tr = self.loop_holonomy().half_trace();

        // 1. Central Non-Abelian Wilson Loop Core: (1/2) Tr(W) in [-1, +1]
        let tr_color = if half_tr > 0.85 {
            Color::Cyan
        } else if half_tr > -0.2 {
            Color::Yellow
        } else {
            Color::LightRed
        };
        ctx.draw(&Circle { x: 0.0, y: 0.0, radius: 17.0, color: tr_color });
        ctx.print(
            -15.0,
            2.0,
            Span::styled("½Tr(W)", Style::default().fg(tr_color).add_modifier(Modifier::BOLD)),
        );
        ctx.print(
            -12.0,
            -6.0,
            Span::styled(
                format!("{:+.2}", half_tr),
                Style::default().fg(tr_color).add_modifier(Modifier::BOLD),
            ),
        );

        // 2. 2x2 Unitary Link Matrices (A0..A5)
        for i in 0..n {
            let next = (i + 1) % n;
            let ((sx, sy), (ex, ey), (mx, my)) = trimmed_link_segment(i, next, n);
            let is_sel = !sel_is_site && sel_idx == i;
            let link_color = if is_sel { Color::LightMagenta } else { Color::Magenta };

            ctx.draw(&CanvasLine { x1: sx, y1: sy, x2: ex, y2: ey, color: link_color });

            let (ax_lbl, ang) = self.links[i].summary();
            let out_len = (mx * mx + my * my).sqrt().max(1.0);
            let tag = if is_sel {
                format!(">A{i}:{} {:.0}°<", ax_lbl.trim(), ang.to_degrees())
            } else {
                format!("A{i}:{} {:.0}°", ax_lbl.trim(), ang.to_degrees())
            };
            ctx.print(
                mx + (mx / out_len) * 14.0 - 13.0,
                my + (my / out_len) * 10.0,
                Span::styled(
                    tag,
                    Style::default().fg(link_color).add_modifier(if is_sel {
                        Modifier::BOLD
                    } else {
                        Modifier::empty()
                    }),
                ),
            );
        }

        // 3. Parallel Transport Ghost Spinor ([t] key)
        if let Some(anim) = transport {
            let i = anim.from_site % n;
            let next = (i + 1) % n;
            let (gx, gy) = transport_pos(i, n, anim.progress);
            // Before midpoint show raw spinor |psi_i>; after midpoint show rotated U_i |psi_i>
            let shown_spinor = if anim.progress < 0.5 {
                self.sites[i]
            } else {
                self.links[i].act(self.sites[i])
            };
            let (bx, _by, bz) = shown_spinor.bloch_vector();
            let hand_len = SITE_RADIUS - 3.5;

            ctx.draw(&Circle { x: gx, y: gy, radius: SITE_RADIUS - 3.0, color: Color::LightCyan });
            ctx.draw(&CanvasLine {
                x1: gx,
                y1: gy,
                x2: gx + hand_len * bx,
                y2: gy + hand_len * bz,
                color: Color::LightCyan,
            });

            if anim.progress >= 0.75 {
                let (x1, y1) = site_pos(next, n);
                let err = self.sites[next].dist_sq(self.links[i].act(self.sites[i]));
                let (msg, col) = if err < 0.03 {
                    ("MATCH!", Color::LightGreen)
                } else {
                    ("MISMATCH!", Color::LightRed)
                };
                ctx.draw(&Circle { x: x1, y: y1, radius: SITE_RADIUS + 5.0, color: col });
                ctx.print(
                    x1 - 12.0,
                    y1 + SITE_RADIUS + 12.0,
                    Span::styled(msg, Style::default().fg(col).add_modifier(Modifier::BOLD)),
                );
            }
        }

        // 4. Sites (S0..S5): 2-Component Spinor Bloch Projections (bx = <σ_x>, bz = <σ_z>)
        for i in 0..n {
            let (cx, cy) = site_pos(i, n);
            let is_sel = sel_is_site && sel_idx == i;
            let spinor = self.sites[i];
            let (bx, by, bz) = spinor.bloch_vector();
            let p_up = spinor.up.norm_sq();

            let site_color = if is_sel { Color::LightYellow } else { Color::Yellow };
            ctx.draw(&Circle { x: cx, y: cy, radius: SITE_RADIUS, color: site_color });
            if is_sel {
                ctx.draw(&Circle { x: cx, y: cy, radius: SITE_RADIUS - 2.0, color: Color::White });
            }

            // Bloch arrow in (X, Z) plane; if arrow points mostly along ±Y, draw inner ring
            let hand_len = SITE_RADIUS - 2.5;
            if (bx * bx + bz * bz).sqrt() > 0.15 {
                ctx.draw(&CanvasLine {
                    x1: cx,
                    y1: cy,
                    x2: cx + hand_len * bx,
                    y2: cy + hand_len * bz,
                    color: if is_sel { Color::White } else { Color::LightYellow },
                });
            } else {
                ctx.draw(&Circle {
                    x: cx,
                    y: cy,
                    radius: 4.5,
                    color: if by >= 0.0 { Color::Cyan } else { Color::Magenta },
                });
            }

            let label = if is_sel {
                format!(">[S{i}] ↑{:.0}%<", p_up * 100.0)
            } else {
                format!("S{i} ↑{:.0}%", p_up * 100.0)
            };
            let ly = if cy >= 0.0 { cy + SITE_RADIUS + 6.0 } else { cy - SITE_RADIUS - 9.0 };
            ctx.print(
                cx - 14.0,
                ly,
                Span::styled(
                    label,
                    Style::default().fg(site_color).add_modifier(if is_sel {
                        Modifier::BOLD
                    } else {
                        Modifier::empty()
                    }),
                ),
            );
        }
    }

    fn live_equations(&self, cursor: usize) -> crate::models::LiveEquations {
        let n = self.len();
        let i = (cursor / 2) % n;
        let next = (i + 1) % n;
        let raw_d = self.sites[next].dist_sq(self.sites[i]);
        let cov_d = self.sites[next].dist_sq(self.links[i].act(self.sites[i]));
        let (lbl, ang) = self.links[i].summary();

        crate::models::LiveEquations {
            naive_line: format!(
                "Naive (Red):     ‖ψ{next} - ψ{i}‖²     = {raw_d:.3}   (breaks under local SU(2) basis rotation)"
            ),
            covariant_line: format!(
                "Covariant (Grn): ‖ψ{next} - U{i}ψ{i}‖²   = {cov_d:.3}   (U{i} = {} {:.0}° ∈ SU(2))",
                lbl.trim(),
                ang.to_degrees()
            ),
        }
    }

    fn math_deep_dive(&self, cursor: usize) -> Vec<String> {
        let i = (cursor / 2) % self.len();
        let u = self.links[i];
        let sp = self.sites[i];
        let hol = self.loop_holonomy();
        vec![
            "NON-ABELIAN SU(2) YANG–MILLS — EXPLICIT 2×2 UNITARY MATRICES".into(),
            "".into(),
            "1. Pauli Generators:  [σ_x, σ_y] = 2i σ_z  (non-commuting Lie algebra su(2))".into(),
            "   U = q₀ I − i(q₁ σ_x + q₂ σ_y + q₃ σ_z)   with   det(U) = q₀² + q₁² + q₂² + q₃² = 1".into(),
            "".into(),
            format!("2. Explicit 2×2 Matrix for Selected Link U{i}:"),
            format!(
                "   [ {:+.3} {:+.3}i    {:+.3} {:+.3}i ]",
                u.q0, -u.q3, -u.q2, -u.q1
            ),
            format!(
                "   [ {:+.3} {:+.3}i    {:+.3} {:+.3}i ]",
                u.q2, -u.q1, u.q0, u.q3
            ),
            "".into(),
            format!(
                "3. Selected Spinor ψ{i} = [ ({:+.2}{:+.2}i),  ({:+.2}{:+.2}i) ]ᵀ",
                sp.up.re, sp.up.im, sp.down.re, sp.down.im
            ),
            format!(
                "4. Gauge-Invariant Wilson Loop Trace:  ½ Tr(W) = q₀(W) = {:+.4}  (+1 = I, -1 = -I)",
                hol.half_trace()
            ),
        ]
    }
}
