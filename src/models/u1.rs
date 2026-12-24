use crate::{
    lesson::GoalCondition,
    math::{wrap_angle, Complex},
    models::{GaugeModel, InspectorReadout, ModelTelemetry, TransportAnim},
    ui::ring_canvas::{site_pos, transport_pos, trimmed_link_segment, SITE_RADIUS},
};
use ratatui::{
    style::{Color, Modifier, Style},
    text::Span,
    widgets::canvas::{Circle, Context, Line as CanvasLine},
};
use std::f64::consts::PI;

pub struct U1Model {
    pub site_phases: Vec<f64>,
    pub link_angles: Vec<f64>,
    pub wave_time: f64,
    pub wave_playing: bool,
}

impl U1Model {
    pub fn new(sites: Vec<f64>, links: Vec<f64>) -> Self {
        Self {
            site_phases: sites.into_iter().map(wrap_angle).collect(),
            link_angles: links.into_iter().map(wrap_angle).collect(),
            wave_time: 0.0,
            wave_playing: false,
        }
    }

    /// Naive comparison: ignores link bridges between sites (`sum |psi_{x+1} - psi_x|^2`).
    /// Breaks under local phase rotations because each site uses its own reference angle.
    fn naive_tension(&self) -> f64 {
        let n = self.len();
        (0..n)
            .map(|x| {
                let next = (x + 1) % n;
                Complex::from_polar(1.0, self.site_phases[next])
                    .sub(Complex::from_polar(1.0, self.site_phases[x]))
                    .norm_sq()
            })
            .sum()
    }

    /// Gauge-covariant comparison: translates neighbor through link U = e^(-i A_x).
    /// Remains 100% invariant under any local U(1) gauge transformation.
    fn covariant_tension(&self) -> f64 {
        let n = self.len();
        (0..n)
            .map(|x| {
                let next = (x + 1) % n;
                let u = Complex::from_polar(1.0, -self.link_angles[x]);
                u.mul(Complex::from_polar(1.0, self.site_phases[next]))
                    .sub(Complex::from_polar(1.0, self.site_phases[x]))
                    .norm_sq()
            })
            .sum()
    }

    /// Closed-loop holonomy (magnetic flux Φ trapped inside the ring): W = prod e^(-i A_x).
    fn net_flux(&self) -> f64 {
        let w = self
            .link_angles
            .iter()
            .fold(Complex::from_polar(1.0, 0.0), |acc, &a| {
                acc.mul(Complex::from_polar(1.0, -a))
            });
        -w.arg()
    }

    /// Steady-state interference intensity at the opposite detector S_{N/2} = cos^2(Φ / 2).
    fn detector_visibility(&self) -> f64 {
        (0.5 * self.net_flux()).cos().powi(2)
    }

    /// Two-path Aharonov-Bohm interference around the ring from S0 to every site `x`:
    /// - Clockwise path:         0 -> 1 -> ... -> x   (picks up phase -sum_{k<x} A_k)
    /// - Counter-clockwise path: 0 -> N-1 -> ... -> x (picks up phase +sum_{k>=x} A_k)
    /// Their relative phase difference at every site equals the enclosed flux Φ!
    /// Notice: |psi_x|^2 is 100% gauge-invariant under `[g]` and `[f]`!
    fn wave_probabilities(&self) -> Vec<f64> {
        let n = self.len();
        // Animated traveling envelope moving from source S0 toward opposite detector S_{N/2}
        let pulse_center = (self.wave_time * 2.2) % ((n as f64 / 2.0) + 1.5);

        (0..n)
            .map(|x| {
                // Envelope weight along each arm (1.0 when paused so steady interference is crystal clear)
                let (env_cw, env_ccw) = if self.wave_playing {
                    (
                        (-0.8 * (x as f64 - pulse_center).powi(2)).exp(),
                        (-0.8 * (((n - x) % n) as f64 - pulse_center).powi(2)).exp(),
                    )
                } else {
                    (1.0, 1.0)
                };

                // Parallel transport along clockwise path (0 -> x)
                let phase_cw: f64 = -(0..x).map(|k| self.link_angles[k]).sum::<f64>();
                // Parallel transport along counter-clockwise path (0 -> N-1 -> ... -> x)
                let phase_ccw: f64 = (x..n).map(|k| self.link_angles[k]).sum::<f64>();

                let amp_cw = Complex::from_polar(0.5 * env_cw, phase_cw);
                let amp_ccw = Complex::from_polar(0.5 * env_ccw, phase_ccw);
                Complex {
                    re: amp_cw.re + amp_ccw.re,
                    im: amp_cw.im + amp_ccw.im,
                }
                .norm_sq()
                .clamp(0.0, 1.0)
            })
            .collect()
    }

    /// Convenience helper: set uniform links so net flux equals `target_flux` (in [0, PI]).
    fn set_uniform_flux(&mut self, target_flux: f64) {
        let per_link = target_flux.clamp(0.0, PI) / (self.len() as f64);
        for a in &mut self.link_angles {
            *a = per_link;
        }
    }
}

impl GaugeModel for U1Model {
    fn len(&self) -> usize {
        self.site_phases.len()
    }

    fn adjust_selected(&mut self, cursor: usize, dir: i8) -> String {
        let idx = cursor / 2;
        let delta = if dir >= 0 { 0.25 } else { -0.25 };
        if cursor % 2 == 0 {
            self.site_phases[idx] = wrap_angle(self.site_phases[idx] + delta);
        } else {
            self.link_angles[idx] = wrap_angle(self.link_angles[idx] + delta);
        }
        "Adjusted selected value. Watch how tension and interference respond.".into()
    }

    fn secondary_action(&mut self, _cursor: usize) -> Option<String> {
        None
    }

    /// True local gauge transformation at `site` by angle alpha = 0.5 rad:
    /// Rotates matter at `site` AND updates both neighboring links so physics stays unchanged.
    fn local_gauge_transform(&mut self, site: usize) -> String {
        let n = self.len();
        let prev = (site + n - 1) % n;
        let alpha = 0.5;
        self.site_phases[site] = wrap_angle(self.site_phases[site] + alpha);
        self.link_angles[site] = wrap_angle(self.link_angles[site] - alpha);
        self.link_angles[prev] = wrap_angle(self.link_angles[prev] + alpha);
        format!("Gauge-twisted Site {site}: Detector intensity |ψ|² stayed 100% UNCHANGED!")
    }

    /// Gauges away links 0..N-2 to zero, concentrating all physical flux onto link N-1.
    fn axial_gauge_fix(&mut self) -> String {
        for i in 0..(self.len() - 1) {
            let needed = self.link_angles[i];
            let site = i + 1;
            self.site_phases[site] = wrap_angle(self.site_phases[site] - needed);
            self.link_angles[site] = wrap_angle(self.link_angles[site] + needed);
            self.link_angles[i] = 0.0;
        }
        "Gauge-fixed A0..A4 to 0! Notice detector intensity |ψ|² is completely unaffected.".into()
    }

    fn on_key(&mut self, code: char) -> Option<String> {
        match code {
            ' ' => {
                self.wave_playing = !self.wave_playing;
                Some(if self.wave_playing {
                    "Wavepacket animation RUNNING — watch pulses split at S0 and interfere at S3!".into()
                } else {
                    "Wavepacket animation PAUSED (showing steady interference pattern).".into()
                })
            }
            '1' => {
                self.set_uniform_flux(0.0);
                Some("Set Φ = 0.00 rad -> Constructive interference (100% at S3)!".into())
            }
            '2' => {
                self.set_uniform_flux(PI);
                Some("Set Φ = π (3.14 rad) -> Complete destructive interference at S3 (0%)!".into())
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
                let n = self.len();
                let prefix_zero = self.link_angles[..n - 1].iter().all(|&a| a.abs() < 0.05);
                prefix_zero && self.net_flux().abs() >= min_flux
            }
            GoalCondition::DestructiveInterference { max_detector } => {
                self.detector_visibility() <= max_detector
            }
            _ => false,
        }
    }

    fn inspect(&self, cursor: usize) -> InspectorReadout {
        let n = self.len();
        let idx = cursor / 2;
        let next = (idx + 1) % n;
        if cursor % 2 == 0 {
            let rad = self.site_phases[idx];
            InspectorReadout {
                badge: format!("Site S{idx}"),
                is_site: true,
                primary: format!("{:+.2} rad ({:.0}°)", rad, rad.to_degrees()),
                secondary: "• Matter phase".into(),
            }
        } else {
            let rad = self.link_angles[idx];
            InspectorReadout {
                badge: format!("Link A{idx}"),
                is_site: false,
                primary: format!("{:+.2} rad ({:.0}°)", rad, rad.to_degrees()),
                secondary: format!("• S{idx}→S{next} bridge"),
            }
        }
    }

    fn telemetry(&self) -> ModelTelemetry {
        let n = self.len();
        let max_e = 4.0 * n as f64;
        let naive = self.naive_tension();
        let cov = self.covariant_tension();
        let flux = self.net_flux();
        let det = self.detector_visibility();
        let regime = if det > 0.75 {
            "CONSTRUCTIVE (100% arrival)"
        } else if det < 0.15 {
            "DESTRUCTIVE (Waves cancel at S3!)"
        } else {
            "PARTIAL INTERFERENCE"
        };
        let anim_tag = if self.wave_playing {
            "▶ PULSING ([Space] Pause)"
        } else {
            "❚❚ STEADY ([Space] Animate Wavepacket)"
        };

        ModelTelemetry {
            canvas_title: format!("U(1) Ring Visualizer — {anim_tag}"),
            controls_hint: "←/→ Select | ↑/↓ Twist | [t] Transport | [g] Gauge | [f] Fix | [Space] Pulse",
            naive_title: "Naive Tension (Fooled!)",
            show_tension_bars: true,
            naive_ratio: naive / max_e,
            naive_label: format!("{naive:.3}"),
            covariant_title: "True Covariant Tension (Invariant!)",
            covariant_ratio: cov / max_e,
            covariant_label: format!("{cov:.3}"),
            holonomy_summary: format!(
                "Flux Φ: {:+.3} rad ({:.0}°)  |  Detector S3 = cos²(Φ/2): {:>3.0}% — {regime}",
                flux,
                flux.to_degrees(),
                det * 100.0
            ),
        }
    }

    fn paint_canvas(&self, ctx: &mut Context, cursor: usize, transport: Option<TransportAnim>) {
        let n = self.len();
        let sel_idx = cursor / 2;
        let sel_is_site = cursor % 2 == 0;
        let flux = self.net_flux();
        let det = self.detector_visibility();
        let probs = self.wave_probabilities();

        // 1. Central Magnetic Solenoid Core (glows & adds rings proportional to |Φ|)
        let flux_strength = (flux.abs() / PI).clamp(0.0, 1.0);
        let core_color = if flux_strength < 0.05 {
            Color::DarkGray
        } else if flux_strength < 0.65 {
            Color::Cyan
        } else {
            Color::LightRed
        };
        ctx.draw(&Circle { x: 0.0, y: 0.0, radius: 14.0, color: core_color });
        if flux_strength > 0.15 {
            ctx.draw(&Circle {
                x: 0.0,
                y: 0.0,
                radius: 14.0 + 14.0 * flux_strength,
                color: core_color,
            });
        }
        ctx.print(
            -14.0,
            -2.0,
            Span::styled(
                format!("Φ={:+.2}", flux),
                Style::default().fg(core_color).add_modifier(Modifier::BOLD),
            ),
        );

        // 2. Link Bridges (A0..A5) connecting neighboring sites + Link Twist Needles
        for i in 0..n {
            let next = (i + 1) % n;
            let ((sx, sy), (ex, ey), (mx, my)) = trimmed_link_segment(i, next, n);
            let is_sel = !sel_is_site && sel_idx == i;
            let link_color = if is_sel { Color::LightMagenta } else { Color::Magenta };

            ctx.draw(&CanvasLine { x1: sx, y1: sy, x2: ex, y2: ey, color: link_color });

            // Midpoint gauge-connection dial showing A_i twist
            let link_ang = self.link_angles[i];
            let dial_r = if is_sel { 8.5 } else { 6.0 };
            ctx.draw(&Circle { x: mx, y: my, radius: dial_r, color: link_color });
            ctx.draw(&CanvasLine {
                x1: mx,
                y1: my,
                x2: mx + dial_r * link_ang.cos(),
                y2: my + dial_r * link_ang.sin(),
                color: if is_sel { Color::White } else { Color::Cyan },
            });

            let out_len = (mx * mx + my * my).sqrt().max(1.0);
            let tag = if is_sel {
                format!(">A{i}:{:+.2}<", link_ang)
            } else {
                format!("A{i}:{:+.2}", link_ang)
            };
            ctx.print(
                mx + (mx / out_len) * 14.0 - 10.0,
                my + (my / out_len) * 11.0,
                Span::styled(tag, Style::default().fg(link_color)),
            );
        }

        // 3. Animated Traveling Wavepacket Pulses (Clockwise & Counter-Clockwise arms)
        if self.wave_playing {
            let half = (n as f64) / 2.0;
            let arm_pos = ((self.wave_time * 1.1) % (half + 0.6)).min(half);
            let seg = arm_pos.floor() as usize;
            let frac = arm_pos - (seg as f64);

            if seg < n / 2 {
                // Clockwise pulse: 0 -> 1 -> 2 -> 3
                let (ax0, ay0) = site_pos(seg, n);
                let (ax1, ay1) = site_pos((seg + 1) % n, n);
                ctx.draw(&Circle {
                    x: ax0 + (ax1 - ax0) * frac,
                    y: ay0 + (ay1 - ay0) * frac,
                    radius: 4.5,
                    color: Color::LightCyan,
                });

                // Counter-clockwise pulse: 0 -> 5 -> 4 -> 3
                let (bx0, by0) = site_pos((n - seg) % n, n);
                let (bx1, by1) = site_pos((n - seg - 1) % n, n);
                ctx.draw(&Circle {
                    x: bx0 + (bx1 - bx0) * frac,
                    y: by0 + (by1 - by0) * frac,
                    radius: 4.5,
                    color: Color::LightCyan,
                });
            }
        }

        // 3b. Parallel Transport Ghost Hand ([t] key)
        if let Some(anim) = transport {
            let i = anim.from_site % n;
            let next = (i + 1) % n;
            let (gx, gy) = transport_pos(i, n, anim.progress);
            // Apply link twist A_i smoothly as the ghost crosses the midpoint (t in 0.35..0.70)
            let twist_blend = ((anim.progress - 0.35) / 0.35).clamp(0.0, 1.0);
            let start_phase = self.site_phases[i];
            let link_twist = self.link_angles[i];
            // U_{i->i+1} transports psi_i forward by +A_i to compare with psi_{i+1}
            let ghost_angle = start_phase + twist_blend * link_twist;

            ctx.draw(&Circle { x: gx, y: gy, radius: SITE_RADIUS - 3.0, color: Color::LightCyan });
            let hand_len = SITE_RADIUS - 3.5;
            ctx.draw(&CanvasLine {
                x1: gx,
                y1: gy,
                x2: gx + hand_len * ghost_angle.cos(),
                y2: gy + hand_len * ghost_angle.sin(),
                color: Color::LightCyan,
            });

            // Upon arrival (t >= 0.75), show Green MATCH or Red MISMATCH ring at target site
            if anim.progress >= 0.75 {
                let (x1, y1) = site_pos(next, n);
                let err = Complex::from_polar(1.0, start_phase + link_twist)
                    .sub(Complex::from_polar(1.0, self.site_phases[next]))
                    .norm_sq();
                let (msg, col) = if err < 0.02 {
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

        // 4. Sites (S0..S5): Big Clock Faces + Wave Intensity Halos
        for i in 0..n {
            let (cx, cy) = site_pos(i, n);
            let is_sel = sel_is_site && sel_idx == i;
            let phase = self.site_phases[i];
            let intensity = probs[i];

            // Wave intensity halo around site (shows constructive vs destructive arrival!)
            if intensity > 0.08 {
                let halo_color = if i == n / 2 {
                    if det > 0.65 {
                        Color::Green
                    } else if det < 0.2 {
                        Color::Red
                    } else {
                        Color::Yellow
                    }
                } else {
                    Color::Cyan
                };
                ctx.draw(&Circle {
                    x: cx,
                    y: cy,
                    radius: SITE_RADIUS + 3.0 + 5.0 * intensity,
                    color: halo_color,
                });
            }

            let site_color = if is_sel { Color::LightYellow } else { Color::Yellow };
            ctx.draw(&Circle { x: cx, y: cy, radius: SITE_RADIUS, color: site_color });
            if is_sel {
                ctx.draw(&Circle { x: cx, y: cy, radius: SITE_RADIUS - 2.0, color: Color::White });
            }

            // Clock hand vector inside the circle
            let hand_len = SITE_RADIUS - 2.5;
            ctx.draw(&CanvasLine {
                x1: cx,
                y1: cy,
                x2: cx + hand_len * phase.cos(),
                y2: cy + hand_len * phase.sin(),
                color: if is_sel { Color::White } else { Color::LightYellow },
            });

            let role = if i == 0 {
                " IN"
            } else if i == n / 2 {
                " DET"
            } else {
                ""
            };
            let label = if is_sel {
                format!(">[S{i}{role}] {:+.2}<", phase)
            } else {
                format!("S{i}{role} {:+.2}", phase)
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
        let t0 = self.site_phases[i];
        let t1 = self.site_phases[next];
        let a = self.link_angles[i];

        let raw_diff = Complex::from_polar(1.0, t1)
            .sub(Complex::from_polar(1.0, t0))
            .norm_sq();
        let cov_diff = Complex::from_polar(1.0, -a)
            .mul(Complex::from_polar(1.0, t1))
            .sub(Complex::from_polar(1.0, t0))
            .norm_sq();

        crate::models::LiveEquations {
            naive_line: format!(
                "Naive (Red):     |ψ{next} - ψ{i}|²        = |e^(i·{:+.2}) - e^(i·{:+.2})|²             = {raw_diff:.3}",
                t1, t0
            ),
            covariant_line: format!(
                "Covariant (Grn): |e^(-iA{i})ψ{next} - ψ{i}|² = |e^(-i·{:+.2})e^(i·{:+.2}) - e^(i·{:+.2})|² = {cov_diff:.3}",
                a, t1, t0
            ),
        }
    }

    fn math_deep_dive(&self, cursor: usize) -> Vec<String> {
        let n = self.len();
        let i = (cursor / 2) % n;
        let flux = self.net_flux();
        let det = self.detector_visibility();
        vec![
            "U(1) LATTICE ELECTRODYNAMICS — GAUGE INVARIANCE & HOLONOMY".into(),
            "".into(),
            "1. Why Ordinary Differences Fail Under Local Phase Twists ψ_x → e^(iα_x) ψ_x:".into(),
            "   ψ_{x+1} − ψ_x  →  e^(iα_{x+1}) ψ_{x+1} − e^(iα_x) ψ_x   (NOT covariant when α_{x+1} ≠ α_x)".into(),
            "".into(),
            "2. Introducing the Gauge Connection U_x = e^(−i A_x) with A_x → A_x + (α_{x+1} − α_x):".into(),
            "   U'_x ψ'_{x+1} − ψ'_x = e^(−iA_x − iα_{x+1} + iα_x) e^(iα_{x+1}) ψ_{x+1} − e^(iα_x) ψ_x".into(),
            "                        = e^(iα_x) [ e^(−iA_x) ψ_{x+1} − ψ_x ]   (Exact cancellation!)".into(),
            "".into(),
            "3. Closed-Loop Wilson Holonomy & Aharonov–Bohm Interference:".into(),
            format!(
                "   W = ∏ e^(−i A_k) = e^(−iΦ)   with   Φ = {:+.3} rad   |   Detector S3 = cos²(Φ/2) = {:.1}%",
                flux,
                det * 100.0
            ),
            format!(
                "   Active Edge A{i}:  θ{i} = {:+.2} rad,  A{i} = {:+.2} rad,  θ{} = {:+.2} rad",
                self.site_phases[i],
                self.link_angles[i],
                (i + 1) % n,
                self.site_phases[(i + 1) % n]
            ),
        ]
    }
}
