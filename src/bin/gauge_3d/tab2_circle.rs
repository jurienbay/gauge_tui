use crate::camera::Camera3D;
use eframe::egui::{self, Color32, Pos2, Shape, Stroke};
use gauge_tui::physics::u1::wrap;
use nalgebra::Vector3;
use std::f64::consts::{PI, TAU};

#[derive(PartialEq, Eq, Clone, Copy)]
enum LinkMode {
    /// Student adjusts site phases and connection dials independently to restore alignment.
    Manual,
    /// Local gauge transformations automatically update incident connections in lockstep.
    GaugeOrbitLocked,
}

pub struct CircleTab {
    /// Polygon sides (`3` = triangle, `6` = hexagon, `12` = dodecagon, `72` = continuous U(1) circle).
    pub sides: usize,
    /// Matter phase angles θ_0, θ_1, θ_2 at the 3 triangle vertices.
    pub theta: [f64; 3],
    /// Directed gauge connections A_01 (S0→S1), A_12 (S1→S2), and A_20 (S2→S0).
    pub conn: [f64; 3],
    /// Active site cursor (`0`, `1`, or `2`) for local phase rotations.
    pub active_site: usize,
    /// Manual vs. Gauge-Orbit Locked mode.
    mode: LinkMode,
}

impl Default for CircleTab {
    fn default() -> Self {
        Self {
            sides: 12,
            theta: [0.0, 0.0, 0.0],
            conn: [0.0, 0.0, 0.0],
            active_site: 0,
            mode: LinkMode::Manual,
        }
    }
}

impl CircleTab {
    /// Covariant phase mismatch on edge `e` (`0`: S0→S1, `1`: S1→S2, `2`: S2→S0):
    /// `Δ_cov(e) = θ_{next} − θ_e − A_e  (mod 2π)`.
    fn edge_cov_error(&self, e: usize) -> f64 {
        let next = (e + 1) % 3;
        wrap(self.theta[next] - self.theta[e] - self.conn[e])
    }

    /// Closed-loop Wilson holonomy phase `Φ = A_01 + A_12 + A_20  (mod 2π)` (strictly gauge-invariant!).
    fn loop_curvature(&self) -> f64 {
        wrap(self.conn[0] + self.conn[1] + self.conn[2])
    }

    fn rotate_site(&mut self, s: usize, delta: f64) {
        self.theta[s] = wrap(self.theta[s] + delta);
        if self.mode == LinkMode::GaugeOrbitLocked {
            let prev = (s + 2) % 3;
            // Outgoing edge A_{s -> s+1} shifts by -delta; incoming edge A_{s-1 -> s} shifts by +delta.
            self.conn[s] = wrap(self.conn[s] - delta);
            self.conn[prev] = wrap(self.conn[prev] + delta);
        }
    }

    pub fn update(&mut self, ctx: &egui::Context, cam: &mut Camera3D) {
        let step_rad = TAU / (self.sides as f64);

        egui::TopBottomPanel::top("tab2_controls").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.label("Fiber Symmetry:");
                ui.selectable_value(&mut self.sides, 3, "N=3 (Z₃)");
                ui.selectable_value(&mut self.sides, 6, "N=6 (Z₆)");
                ui.selectable_value(&mut self.sides, 12, "N=12 (Z₁₂)");
                ui.selectable_value(&mut self.sides, 72, "N→∞ (U(1))");
                ui.separator();

                ui.label("Mode:");
                ui.selectable_value(&mut self.mode, LinkMode::Manual, "Manual Connections");
                ui.selectable_value(&mut self.mode, LinkMode::GaugeOrbitLocked, "Locked Gauge Orbit");
                ui.separator();

                ui.label("Site:");
                ui.selectable_value(&mut self.active_site, 0, "S0");
                ui.selectable_value(&mut self.active_site, 1, "S1");
                ui.selectable_value(&mut self.active_site, 2, "S2");

                if ui.button("↻ Rotate Site (+2π/N)").clicked() {
                    self.rotate_site(self.active_site, step_rad);
                }
                if ui.button("↺ Rotate Site (−2π/N)").clicked() {
                    self.rotate_site(self.active_site, -step_rad);
                }
            });

            ui.add_space(3.0);
            ui.horizontal_wrapped(|ui| {
                ui.label("Manual Connection Dials:");
                for (e, lbl) in [(0, "A₀₁"), (1, "A₁₂"), (2, "A₂₀")] {
                    if ui.button(format!("{lbl} −")).clicked() {
                        self.conn[e] = wrap(self.conn[e] - step_rad);
                    }
                    if ui.button(format!("{lbl} +")).clicked() {
                        self.conn[e] = wrap(self.conn[e] + step_rad);
                    }
                }
                ui.separator();

                if ui.button("⚡ Inject Loop Curvature (Φ = π)").clicked() {
                    self.theta = [0.0, 0.0, 0.0];
                    self.conn = [0.0, 0.0, PI];
                    self.mode = LinkMode::Manual;
                }
                if ui.button("✓ Pure Gauge Scramble (Φ = 0)").clicked() {
                    self.theta = [0.0, 1.05, -0.85];
                    self.conn = [1.05, -1.90, 0.85];
                    self.mode = LinkMode::GaugeOrbitLocked;
                }
                if ui.button("↺ Reset Flat").clicked() {
                    *self = Self::default();
                }
            });
            ui.add_space(4.0);
        });

        egui::TopBottomPanel::bottom("tab2_lesson").show(ctx, |ui| {
            ui.add_space(6.0);
            let phi = self.loop_curvature();
            let errs = [self.edge_cov_error(0), self.edge_cov_error(1), self.edge_cov_error(2)];
            let all_aligned = errs.iter().all(|&e| e.abs() < 0.04);
            let is_flat = phi.abs() < 0.04;

            ui.colored_label(
                Color32::LIGHT_BLUE,
                format!(
                    "1. 3-Site Closed Loop:  Edge Mismatches  Δ₀₁ = {:+.2} rad,  Δ₁₂ = {:+.2} rad,  Δ₂₀ = {:+.2} rad   |   {}",
                    errs[0],
                    errs[1],
                    errs[2],
                    if all_aligned {
                        "ALL 3 EDGES COVARIANTLY ALIGNED!"
                    } else if !is_flat {
                        "FRUSTRATED LOOP: Because Φ ≠ 0, it is impossible to align all 3 edges simultaneously!"
                    } else {
                        "EDGE MISMATCH: Adjust connection dials A_ij (or switch to Locked Gauge Orbit) to align neighbors."
                    }
                ),
            );
            ui.colored_label(
                if is_flat { Color32::LIGHT_GREEN } else { Color32::LIGHT_RED },
                format!(
                    "2. Gauge-Invariant Curvature (Wilson Holonomy):  Φ = A₀₁ + A₁₂ + A₂₀ = {:+.2} rad ({:.0}°)   →   {}",
                    phi,
                    phi.to_degrees(),
                    if is_flat {
                        "FLAT CONNECTION (Φ = 0): Pure gauge — can always be aligned to zero tension."
                    } else {
                        "NON-ZERO CURVATURE (Φ ≠ 0): Real physical field — persists under every local gauge transformation!"
                    }
                ),
            );
            ui.add_space(6.0);
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            let rect = ui.available_rect_before_wrap();
            cam.handle_orbit(ui, rect, "tab2_orbit");
            let painter = ui.painter();
            painter.rect_stroke(rect, 6.0_f32, Stroke::new(1.0_f32, Color32::DARK_GRAY));

            let scale = (rect.width().min(rect.height()) * 0.25) as f64;
            let site_pos = [
                Vector3::new(0.0, 1.05, 0.0),    // S0 (Top)
                Vector3::new(1.18, -0.78, 0.0),  // S1 (Bottom-Right)
                Vector3::new(-1.18, -0.78, 0.0), // S2 (Bottom-Left)
            ];
            let edge_names = ["A₀₁", "A₁₂", "A₂₀"];

            // Draw 3 directed edges and connection dials
            for e in 0..3 {
                let next = (e + 1) % 3;
                let err = self.edge_cov_error(e).abs();
                let edge_col = if err < 0.04 {
                    Color32::LIGHT_GREEN
                } else {
                    Color32::LIGHT_RED
                };

                let p0 = cam.project(site_pos[e], rect, scale);
                let p1 = cam.project(site_pos[next], rect, scale);
                painter.line_segment([p0, p1], Stroke::new(3.0_f32, edge_col));

                let mid = (site_pos[e] + site_pos[next]) * 0.5;
                let m_scr = cam.project(mid, rect, scale);
                painter.add(Shape::circle_filled(m_scr, 20.0_f32, Color32::from_rgb(20, 24, 34)));
                painter.add(Shape::circle_stroke(m_scr, 20.0_f32, Stroke::new(2.2_f32, edge_col)));

                let dial_a = PI / 2.0 + self.conn[e];
                let d_tip = Pos2::new(
                    m_scr.x + 17.0 * (dial_a.cos() as f32),
                    m_scr.y - 17.0 * (dial_a.sin() as f32),
                );
                painter.line_segment([m_scr, d_tip], Stroke::new(2.5_f32, Color32::LIGHT_BLUE));

                painter.text(
                    Pos2::new(m_scr.x, m_scr.y - 29.0),
                    egui::Align2::CENTER_CENTER,
                    format!("{} = {:+.2}", edge_names[e], self.conn[e]),
                    egui::FontId::proportional(13.0),
                    edge_col,
                );
            }

            // Draw center loop holonomy badge Φ
            let center_scr = cam.project(Vector3::new(0.0, -0.18, 0.0), rect, scale);
            let phi = self.loop_curvature();
            let phi_col = if phi.abs() < 0.04 {
                Color32::LIGHT_GREEN
            } else {
                Color32::LIGHT_RED
            };
            painter.text(
                center_scr,
                egui::Align2::CENTER_CENTER,
                format!("Loop Curvature\nΦ = {:+.2} rad", phi),
                egui::FontId::proportional(15.0),
                phi_col,
            );

            // Draw 3 site fiber polygons and matter phase vectors
            let r_node = 0.44;
            for s in 0..3 {
                let c = site_pos[s];
                let is_sel = s == self.active_site;
                let ring_col = if is_sel {
                    Color32::LIGHT_YELLOW
                } else {
                    Color32::from_rgb(120, 190, 255)
                };

                let mut prev = None;
                for k in 0..=self.sides {
                    let a = PI / 2.0 + TAU * (k as f64) / (self.sides as f64);
                    let pt = cam.project(c + Vector3::new(r_node * a.cos(), r_node * a.sin(), 0.0), rect, scale);
                    if let Some(p0) = prev {
                        painter.line_segment([p0, pt], Stroke::new(if is_sel { 2.5_f32 } else { 1.6_f32 }, ring_col));
                    }
                    prev = Some(pt);
                }

                let origin = cam.project(c, rect, scale);
                let hand_a = PI / 2.0 + self.theta[s];
                let tip = cam.project(
                    c + Vector3::new(r_node * 0.86 * hand_a.cos(), r_node * 0.86 * hand_a.sin(), 0.0),
                    rect,
                    scale,
                );
                painter.line_segment([origin, tip], Stroke::new(3.2_f32, Color32::WHITE));
                painter.add(Shape::circle_filled(tip, 4.5_f32, Color32::WHITE));

                let lbl_offset = if s == 0 {
                    Vector3::new(0.0, 0.62, 0.0)
                } else {
                    Vector3::new(0.0, -0.62, 0.0)
                };
                let lbl_pos = cam.project(c + lbl_offset, rect, scale);
                painter.text(
                    lbl_pos,
                    egui::Align2::CENTER_CENTER,
                    format!("S{s} (θ={:+.2})", self.theta[s]),
                    egui::FontId::proportional(14.0),
                    ring_col,
                );
            }
        });
    }
}
