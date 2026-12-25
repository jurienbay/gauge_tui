use crate::camera::{draw_prism, rot3, Camera3D};
use eframe::egui::{self, Color32, Pos2, Stroke};
use gauge_tui::physics::d3::D3;
use nalgebra::{Matrix3, Vector3};
use std::f64::consts::PI;

pub struct PrismTab {
    pub left: D3,
    pub right: D3,
    pub connection: D3,
    pub left_history: Vec<&'static str>,
    pub right_history: Vec<&'static str>,
    /// Smooth visual interpolation for the most recent generator action.
    pub anim_t: f64,
    pub left_anim: (f64, f64),  // (rot_z, reflect_y)
    pub right_anim: (f64, f64), // (rot_z, reflect_y)
}

impl Default for PrismTab {
    fn default() -> Self {
        Self {
            left: D3::IDENTITY,
            right: D3::IDENTITY,
            connection: D3::IDENTITY,
            left_history: vec!["e"],
            right_history: vec!["e"],
            anim_t: 1.0,
            left_anim: (0.0, 0.0),
            right_anim: (0.0, 0.0),
        }
    }
}

impl PrismTab {
    fn apply_left(&mut self, g: D3, tok: &'static str, d_rot: f64, d_reflect: f64) {
        self.left = g.mul(self.left);
        // Local gauge transformation law: connection U updates as U * g^(-1) so U * left stays invariant.
        self.connection = self.connection.mul(g.inv());
        self.left_history.push(tok);
        if self.left_history.len() > 6 {
            self.left_history.remove(0);
        }
        self.left_anim = (d_rot, d_reflect);
        self.anim_t = 0.0;
    }

    fn apply_right(&mut self, g: D3, tok: &'static str, d_rot: f64, d_reflect: f64) {
        self.right = g.mul(self.right);
        self.right_history.push(tok);
        if self.right_history.len() > 6 {
            self.right_history.remove(0);
        }
        self.right_anim = (d_rot, d_reflect);
        self.anim_t = 0.0;
    }

    fn target_matrix(state: D3) -> Matrix3<f64> {
        let r_z = rot3(2, (state.rot as f64) * (2.0 * PI / 3.0));
        let r_y = if state.flipped { rot3(1, PI) } else { Matrix3::identity() };
        r_z * r_y
    }

    pub fn update(&mut self, ctx: &egui::Context, cam: &mut Camera3D) {
        if self.anim_t < 1.0 {
            self.anim_t = (self.anim_t + 0.06).min(1.0);
            ctx.request_repaint();
        }

        egui::TopBottomPanel::top("tab1_controls").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.strong("Left Prism (A):");
                if ui.button("↻ Rotate +120° (r)").clicked() {
                    self.apply_left(D3::new(1, false), "r", 2.0 * PI / 3.0, 0.0);
                }
                if ui.button("⇄ Reflect (s)").clicked() {
                    self.apply_left(D3::new(0, true), "s", 0.0, PI);
                }
                ui.separator();

                ui.strong("Right Prism (B):");
                if ui.button("↻ Rotate +120° (r)").clicked() {
                    self.apply_right(D3::new(1, false), "r", 2.0 * PI / 3.0, 0.0);
                }
                if ui.button("⇄ Reflect (s)").clicked() {
                    self.apply_right(D3::new(0, true), "s", 0.0, PI);
                }
                ui.separator();

                if ui.button("⚡ Demo: (r · s) vs (s · r)").clicked() {
                    *self = Self::default();
                    self.apply_left(D3::new(0, true), "s", 0.0, 0.0);
                    self.apply_left(D3::new(1, false), "r", 2.0 * PI / 3.0, 0.0);
                    self.apply_right(D3::new(1, false), "r", 0.0, 0.0);
                    self.apply_right(D3::new(0, true), "s", 0.0, PI);
                }
                if ui.button("↺ Reset").clicked() {
                    *self = Self::default();
                }
            });
            ui.add_space(4.0);
        });

        egui::TopBottomPanel::bottom("tab1_lesson").show(ctx, |ui| {
            ui.add_space(6.0);
            let transported = self.connection.mul(self.left);
            let aligned = transported == self.right;
            ui.colored_label(
                Color32::LIGHT_BLUE,
                "1. Symmetry: A rigid transformation leaving the 3D prism occupying the exact same footprint while permuting vertices {1, 2, 3}.",
            );
            ui.colored_label(
                Color32::YELLOW,
                format!(
                    "2. Non-Abelian Composition: Left = {} ({})  vs.  Right = {} ({})  →  {}",
                    self.left.label(),
                    self.left_history.join(" → "),
                    self.right.label(),
                    self.right_history.join(" → "),
                    if self.left == self.right { "IDENTICAL STATES" } else { "DISTINCT STATES (Order Matters: r·s ≠ s·r)" }
                ),
            );
            ui.colored_label(
                if aligned { Color32::LIGHT_GREEN } else { Color32::LIGHT_RED },
                format!(
                    "3. Gauge Connection U = {}:  U · Left = {} · {} = {}  vs.  Right = {}  →  {}",
                    self.connection.label(),
                    self.connection.label(),
                    self.left.label(),
                    transported.label(),
                    self.right.label(),
                    if aligned { "COVARIANTLY ALIGNED (Connection U compensated for Left's local transformation)" } else { "MISMATCH (Right transformed independently)" }
                ),
            );
            ui.add_space(6.0);
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            let rect = ui.available_rect_before_wrap();
            cam.handle_orbit(ui, rect, "tab1_orbit");
            let painter = ui.painter();
            painter.rect_stroke(rect, 6.0_f32, Stroke::new(1.0_f32, Color32::DARK_GRAY));

            let scale = (rect.width().min(rect.height()) * 0.25) as f64;
            let rem = 1.0 - self.anim_t;
            let mat_l = rot3(2, -rem * self.left_anim.0) * rot3(1, -rem * self.left_anim.1) * Self::target_matrix(self.left);
            let mat_r = rot3(2, -rem * self.right_anim.0) * rot3(1, -rem * self.right_anim.1) * Self::target_matrix(self.right);

            let pos_l = Vector3::new(-1.35, 0.0, 0.0);
            let pos_r = Vector3::new(1.35, 0.0, 0.0);

            // Draw Gauge Connection link variable U connecting Left and Right prisms
            let p_l = cam.project(pos_l + Vector3::new(0.65, 0.0, 0.0), rect, scale);
            let p_r = cam.project(pos_r + Vector3::new(-0.65, 0.0, 0.0), rect, scale);
            painter.line_segment([p_l, p_r], Stroke::new(3.0_f32, Color32::from_rgb(210, 110, 255)));
            painter.text(
                Pos2::new((p_l.x + p_r.x) * 0.5, (p_l.y + p_r.y) * 0.5 - 16.0),
                egui::Align2::CENTER_CENTER,
                format!("Connection U = {}", self.connection.label()),
                egui::FontId::proportional(15.0),
                Color32::from_rgb(230, 150, 255),
            );

            draw_prism(painter, cam, rect, scale, pos_l, mat_l, self.left.vertices(), Color32::LIGHT_YELLOW);
            draw_prism(painter, cam, rect, scale, pos_r, mat_r, self.right.vertices(), Color32::LIGHT_BLUE);
        });
    }
}
