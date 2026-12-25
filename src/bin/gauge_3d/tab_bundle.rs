use crate::camera::Camera3D;
use eframe::egui::{self, Color32, Shape, Stroke};
use gauge_tui::physics::u1::wrap;
use nalgebra::Vector3;
use std::f64::consts::{PI, TAU};

const N_SITES: usize = 6;

pub struct BundleTab {
    /// Matter phase θ_i on each circular fiber (`i = 0..6`).
    pub theta: [f64; N_SITES],
    /// Gauge connection A_i on each link `i -> (i+1) % 6`.
    pub conn: [f64; N_SITES],
    /// Visual fiber rotation offset α_i showing how each circular fiber has been twisted.
    pub fiber_twist: [f64; N_SITES],
    /// Selected lattice site `0..6`.
    pub active_site: usize,
    /// When true, wraps the 6 fibers into a closed torus; when false, shows an unrolled cylinder with periodic ghost `S0'`.
    pub closed_torus: bool,
}

impl Default for BundleTab {
    fn default() -> Self {
        Self {
            theta: [0.0; N_SITES],
            conn: [0.0; N_SITES],
            fiber_twist: [0.0; N_SITES],
            active_site: 2,
            closed_torus: false,
        }
    }
}

impl BundleTab {
    /// Closed-loop Wilson holonomy phase `Φ = ∑ A_i (mod 2π)`.
    fn net_flux(&self) -> f64 {
        wrap(self.conn.iter().sum())
    }

    /// Total covariant tension `∑ |e^(-i A_i) ψ_{i+1} - ψ_i|^2`.
    fn covariant_tension(&self) -> f64 {
        (0..N_SITES)
            .map(|i| {
                let next = (i + 1) % N_SITES;
                let diff = wrap(self.theta[next] - self.theta[i] - self.conn[i]);
                4.0 * (0.5 * diff).sin().powi(2)
            })
            .sum()
    }

    /// Apply a genuine local gauge transformation at `site`:
    /// twists the circular fiber by `alpha`, shifts `θ_site -> θ_site + alpha`,
    /// and updates incident connections `A_{prev} -> A_{prev} + alpha`, `A_site -> A_site - alpha`.
    fn apply_local_gauge(&mut self, site: usize, alpha: f64) {
        let prev = (site + N_SITES - 1) % N_SITES;
        self.fiber_twist[site] = wrap(self.fiber_twist[site] + alpha);
        self.theta[site] = wrap(self.theta[site] + alpha);
        self.conn[site] = wrap(self.conn[site] - alpha);
        self.conn[prev] = wrap(self.conn[prev] + alpha);
    }

    /// 3D point on fiber `slot` (`0..=6` on unrolled cylinder, `0..6` on closed torus) at fiber angle `phi`.
    fn fiber_point(&self, slot: usize, phi: f64) -> Vector3<f64> {
        let r_fiber = 0.56;
        if self.closed_torus {
            let i = slot % N_SITES;
            let base_a = PI / 2.0 - TAU * (i as f64) / (N_SITES as f64);
            let major_r = 1.45;
            let radial = major_r + r_fiber * phi.cos();
            Vector3::new(radial * base_a.cos(), r_fiber * phi.sin(), radial * base_a.sin())
        } else {
            // Unrolled cylinder along X from -1.8 to +1.8 (slot 6 is the periodic image S0')
            let x = -1.8 + 3.6 * (slot as f64) / (N_SITES as f64);
            Vector3::new(x, r_fiber * phi.sin(), r_fiber * phi.cos())
        }
    }

    fn fiber_center(&self, slot: usize) -> Vector3<f64> {
        if self.closed_torus {
            let i = slot % N_SITES;
            let base_a = PI / 2.0 - TAU * (i as f64) / (N_SITES as f64);
            let major_r = 1.45;
            Vector3::new(major_r * base_a.cos(), 0.0, major_r * base_a.sin())
        } else {
            let x = -1.8 + 3.6 * (slot as f64) / (N_SITES as f64);
            Vector3::new(x, 0.0, 0.0)
        }
    }

    pub fn update(&mut self, ctx: &egui::Context, cam: &mut Camera3D) {
        egui::TopBottomPanel::top("bundle_controls").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.label("Base Site:");
                for s in 0..N_SITES {
                    ui.selectable_value(&mut self.active_site, s, format!("x{s}"));
                }
                ui.separator();

                if ui.button("↻ Twist Fiber +0.40 rad (Local Gauge)").clicked() {
                    self.apply_local_gauge(self.active_site, 0.40);
                }
                if ui.button("↺ Twist Fiber −0.40 rad").clicked() {
                    self.apply_local_gauge(self.active_site, -0.40);
                }
                ui.separator();

                if ui.button("⚡ Inject Loop Flux (Φ = π)").clicked() {
                    self.theta = [0.0; N_SITES];
                    self.fiber_twist = [0.0; N_SITES];
                    self.conn = [PI / (N_SITES as f64); N_SITES];
                }
                if ui.button("🌀 Random Gauge Orbit").clicked() {
                    for s in 0..N_SITES {
                        let a = 0.65 * ((s as f64 + 1.0) * 1.7).sin();
                        self.apply_local_gauge(s, a);
                    }
                }
                ui.checkbox(&mut self.closed_torus, "Closed Torus View");
                if ui.button("↺ Reset Flat").clicked() {
                    *self = Self::default();
                }
            });
            ui.add_space(4.0);
        });

        egui::TopBottomPanel::bottom("bundle_lesson").show(ctx, |ui| {
            ui.add_space(6.0);
            let flux = self.net_flux();
            let tension = self.covariant_tension();
            ui.colored_label(
                Color32::LIGHT_BLUE,
                "1. Principal U(1) Fiber Bundle: Base space M (horizontal sites x₀..x₅) × Internal U(1) circle fiber F_x at every point.",
            );
            ui.colored_label(
                Color32::YELLOW,
                "2. Local Gauge Transformation: Twisting fiber x_i rotates its reference tick (magenta) and slides the matter section ψ(x) (gold) along the circle while tilting connection A_i (cyan).",
            );
            ui.colored_label(
                if flux.abs() < 0.04 { Color32::LIGHT_GREEN } else { Color32::LIGHT_RED },
                format!(
                    "3. Covariant Tension E_cov = {:.3} (INVARIANT!)  |  Closed-Loop Holonomy Φ = {:+.2} rad ({:.0}°) — {}",
                    tension,
                    flux,
                    flux.to_degrees(),
                    if flux.abs() < 0.04 {
                        "Flat Bundle (Φ = 0): Parallel transport around the loop returns to the exact starting height."
                    } else {
                        "Curved Bundle (Φ ≠ 0): Parallel transport (cyan dashed) returns shifted by Φ around the closed loop!"
                    }
                ),
            );
            ui.add_space(6.0);
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            let rect = ui.available_rect_before_wrap();
            cam.handle_orbit(ui, rect, "bundle_orbit");
            let painter = ui.painter();
            painter.rect_stroke(rect, 6.0_f32, Stroke::new(1.0_f32, Color32::DARK_GRAY));

            let scale = (rect.width().min(rect.height()) * 0.27) as f64;
            let total_slots = if self.closed_torus { N_SITES } else { N_SITES + 1 };

            // 1. Draw base space axis/ring connecting fiber centers
            for slot in 0..N_SITES {
                let next_slot = if self.closed_torus { (slot + 1) % N_SITES } else { slot + 1 };
                let c0 = cam.project(self.fiber_center(slot), rect, scale);
                let c1 = cam.project(self.fiber_center(next_slot), rect, scale);
                painter.line_segment([c0, c1], Stroke::new(1.6_f32, Color32::from_gray(90)));
            }

            // 2. Draw circular U(1) fiber at each site + local reference gauge tick (α_i)
            for slot in 0..total_slots {
                let i = slot % N_SITES;
                let is_sel = i == self.active_site && slot < N_SITES;
                let is_ghost = slot == N_SITES;
                let ring_col = if is_sel {
                    Color32::LIGHT_YELLOW
                } else if is_ghost {
                    Color32::from_gray(110)
                } else {
                    Color32::from_rgb(95, 165, 235)
                };

                let segs = 48;
                let mut prev = None;
                for k in 0..=segs {
                    let phi = TAU * (k as f64) / (segs as f64);
                    let pt = cam.project(self.fiber_point(slot, phi), rect, scale);
                    if let Some(p0) = prev {
                        painter.line_segment([p0, pt], Stroke::new(if is_sel { 2.4_f32 } else { 1.4_f32 }, ring_col));
                    }
                    prev = Some(pt);
                }

                // Local gauge frame marker (shows how much this fiber has been twisted by α_i)
                let ref_inner = cam.project(self.fiber_center(slot), rect, scale);
                let ref_outer = cam.project(self.fiber_point(slot, self.fiber_twist[i]), rect, scale);
                painter.line_segment([ref_inner, ref_outer], Stroke::new(1.8_f32, Color32::from_rgb(220, 110, 255)));

                let lbl = if is_ghost { "x₀ (periodic)".to_string() } else { format!("x{i}") };
                let lbl_pos = cam.project(self.fiber_center(slot) + Vector3::new(0.0, -0.78, 0.0), rect, scale);
                painter.text(lbl_pos, egui::Align2::CENTER_CENTER, lbl, egui::FontId::proportional(13.0), ring_col);
            }

            // 3. Draw Matter Section ψ(x_i) = e^(i θ_i) (Gold curve) & Parallel Transport Curve (Cyan)
            let mut transport_ang = self.theta[0];
            for slot in 0..N_SITES {
                let i = slot % N_SITES;
                let next_slot = if self.closed_torus { (slot + 1) % N_SITES } else { slot + 1 };
                let next_i = next_slot % N_SITES;

                // Matter section segment connecting θ_i -> θ_{i+1}
                let m0 = cam.project(self.fiber_point(slot, self.theta[i]), rect, scale);
                let m1 = cam.project(self.fiber_point(next_slot, self.theta[next_i]), rect, scale);
                painter.line_segment([m0, m1], Stroke::new(3.2_f32, Color32::from_rgb(255, 220, 80)));
                painter.add(Shape::circle_filled(m0, 4.8_f32, Color32::from_rgb(255, 220, 80)));

                // Parallel-transported horizontal lift (accumulates +A_i across each link)
                let next_transport = wrap(transport_ang + self.conn[i]);
                let t0 = cam.project(self.fiber_point(slot, transport_ang), rect, scale);
                let t1 = cam.project(self.fiber_point(next_slot, next_transport), rect, scale);
                painter.line_segment([t0, t1], Stroke::new(2.0_f32, Color32::from_rgb(80, 235, 255)));
                if slot == N_SITES - 1 {
                    painter.add(Shape::circle_filled(t1, 5.2_f32, Color32::from_rgb(80, 235, 255)));
                }
                transport_ang = next_transport;
            }
        });
    }
}
