use crate::camera::{rot3, Camera3D};
use eframe::egui::{self, Color32, Pos2, Rect, Shape, Stroke, Vec2};
use gauge_tui::physics::su2::{bloch_xyz, su2_rot, Spinor};
use nalgebra::Vector3;
use num_complex::Complex64;
use std::f64::consts::{PI, TAU};

pub struct SpinorTab {
    pub angle_deg: f64,
    pub axis: u8,
    pub spinning: bool,
    pub untangle_t: Option<f64>,
}

impl Default for SpinorTab {
    fn default() -> Self {
        Self {
            angle_deg: 0.0,
            axis: 2,
            spinning: false,
            untangle_t: None,
        }
    }
}

impl SpinorTab {
    pub fn update(&mut self, ctx: &egui::Context, cam: &mut Camera3D) {
        if self.spinning {
            self.angle_deg = (self.angle_deg + 1.4) % 720.0;
            ctx.request_repaint();
        }
        if let Some(t) = self.untangle_t {
            let next = t + 0.014;
            if next >= 1.0 {
                if (self.angle_deg - 720.0).abs() < 25.0 || self.angle_deg.abs() < 25.0 {
                    self.angle_deg = 0.0;
                }
                self.untangle_t = None;
            } else {
                self.untangle_t = Some(next);
                ctx.request_repaint();
            }
        }

        let rad = self.angle_deg.to_radians();
        let u_su2 = su2_rot(self.axis, rad);
        let r_so3 = rot3(self.axis, rad);
        let half_trace = 0.5 * u_su2.trace().re;
        let psi_0 = su2_rot(1, 0.85) * Spinor::new(Complex64::new(1.0, 0.0), Complex64::new(0.0, 0.0));
        let psi_rot = u_su2 * psi_0;

        egui::TopBottomPanel::top("tab3_controls").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.label("Axis:");
                ui.selectable_value(&mut self.axis, 0, "X (σ_x)");
                ui.selectable_value(&mut self.axis, 1, "Y (σ_y)");
                ui.selectable_value(&mut self.axis, 2, "Z (σ_z)");
                ui.separator();
                ui.add(egui::Slider::new(&mut self.angle_deg, 0.0..=720.0).text("Rotation θ (°)").step_by(1.0));
                if ui.button("0° (+I)").clicked() { self.angle_deg = 0.0; self.untangle_t = None; }
                if ui.button("360° (−I)").clicked() { self.angle_deg = 360.0; self.untangle_t = None; }
                if ui.button("720° (+I)").clicked() { self.angle_deg = 720.0; self.untangle_t = None; }
                if ui.button(if self.spinning { "⏸ Pause" } else { "▶ Auto-Spin" }).clicked() {
                    self.spinning = !self.spinning;
                }
                if ui.button("🎗 Untangle Belt").clicked() {
                    self.untangle_t = Some(0.0);
                }
            });
            ui.add_space(4.0);
        });

        egui::TopBottomPanel::bottom("tab3_math").show(ctx, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.monospace(format!(
                    "SU(2) 2×2 Spinor Matrix U(θ/2):  [ ({:+.2}{:+.2}i)  ({:+.2}{:+.2}i) ]     |     SO(3) 3×3 Cube Matrix R(θ):  [{:+.2} {:+.2} {:+.2}]",
                    u_su2[(0, 0)].re, u_su2[(0, 0)].im, u_su2[(0, 1)].re, u_su2[(0, 1)].im,
                    r_so3[(0, 0)], r_so3[(0, 1)], r_so3[(0, 2)]
                ));
            });
            ui.horizontal(|ui| {
                ui.monospace(format!(
                    "½Tr(U) = cos(θ/2) = {:+.3}        [ ({:+.2}{:+.2}i)  ({:+.2}{:+.2}i) ]     |     ker(SU(2)→SO(3)) = {{+I, −I}}  [{:+.2} {:+.2} {:+.2}]",
                    half_trace,
                    u_su2[(1, 0)].re, u_su2[(1, 0)].im, u_su2[(1, 1)].re, u_su2[(1, 1)].im,
                    r_so3[(1, 0)], r_so3[(1, 1)], r_so3[(1, 2)]
                ));
            });
            ui.add_space(6.0);
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            let avail = ui.available_rect_before_wrap();
            cam.handle_orbit(ui, avail, "tab3_orbit");
            let half_w = avail.width() * 0.5 - 6.0;
            let left_rect = Rect::from_min_size(avail.min, Vec2::new(half_w, avail.height()));
            let right_rect = Rect::from_min_size(Pos2::new(avail.min.x + half_w + 12.0, avail.min.y), Vec2::new(half_w, avail.height()));

            let painter = ui.painter();
            self.paint_belt(painter, cam, left_rect, rad, r_so3);
            self.paint_bloch(painter, cam, right_rect, psi_0, psi_rot);
        });
    }

    fn paint_belt(&self, painter: &egui::Painter, cam: &Camera3D, rect: Rect, rad: f64, r_cube: nalgebra::Matrix3<f64>) {
        painter.rect_stroke(rect, 6.0_f32, Stroke::new(1.0_f32, Color32::DARK_GRAY));
        painter.text(rect.min + Vec2::new(12.0, 10.0), egui::Align2::LEFT_TOP, "Tethered Object: 360° Knots Belt (U = −I), 720° Untangles (U = +I)", egui::FontId::proportional(15.0), Color32::LIGHT_BLUE);

        let scale = (rect.width().min(rect.height()) * 0.24) as f64;
        let (mut prev_t, mut prev_b) = (None, None);
        for s in 0..=64 {
            let u = (s as f64) / 64.0;
            let x = -2.2 + 1.85 * u;
            let mut r_seg = rot3(self.axis, u * rad);
            let mut bump_vec = Vector3::zeros();
            if let Some(t) = self.untangle_t {
                bump_vec.y = 1.45 * (PI * t).sin() * (PI * u).sin();
                if (self.angle_deg - 720.0).abs() < 30.0 {
                    r_seg = rot3(self.axis, u * rad - t * TAU * 2.0 * u);
                }
            }
            let pt = cam.project(Vector3::new(x, 0.0, 0.0) + bump_vec + r_seg * Vector3::new(0.0, 0.28, 0.0), rect, scale);
            let pb = cam.project(Vector3::new(x, 0.0, 0.0) + bump_vec + r_seg * Vector3::new(0.0, -0.28, 0.0), rect, scale);
            let col = if (r_seg * Vector3::z()).z >= 0.0 { Color32::from_rgb(80, 220, 255) } else { Color32::from_rgb(255, 140, 70) };
            painter.line_segment([pt, pb], Stroke::new(2.0_f32, col));
            if let (Some(a), Some(b)) = (prev_t, prev_b) {
                painter.line_segment([a, pt], Stroke::new(2.0_f32, col));
                painter.line_segment([b, pb], Stroke::new(2.0_f32, col));
            }
            prev_t = Some(pt);
            prev_b = Some(pb);
        }

        let c = 0.35;
        let corners = [
            Vector3::new(-c, -c, -c), Vector3::new(c, -c, -c), Vector3::new(c, c, -c), Vector3::new(-c, c, -c),
            Vector3::new(-c, -c, c), Vector3::new(c, -c, c), Vector3::new(c, c, c), Vector3::new(-c, c, c),
        ];
        for (a, b) in [(0,1),(1,2),(2,3),(3,0),(4,5),(5,6),(6,7),(7,4),(0,4),(1,5),(2,6),(3,7)] {
            painter.line_segment([cam.project(r_cube * corners[a], rect, scale), cam.project(r_cube * corners[b], rect, scale)], Stroke::new(2.2_f32, Color32::LIGHT_YELLOW));
        }
    }

    fn paint_bloch(&self, painter: &egui::Painter, cam: &Camera3D, rect: Rect, psi_0: Spinor, psi_rot: Spinor) {
        painter.rect_stroke(rect, 6.0_f32, Stroke::new(1.0_f32, Color32::DARK_GRAY));
        painter.text(rect.min + Vec2::new(12.0, 10.0), egui::Align2::LEFT_TOP, "3D Bloch Sphere: +ψ and −ψ Project to Same Arrow", egui::FontId::proportional(15.0), Color32::LIGHT_GREEN);

        let scale = (rect.width().min(rect.height()) * 0.30) as f64;
        let center = cam.project(Vector3::zeros(), rect, scale);
        for plane in 0..3 {
            let mut prev = None;
            for k in 0..=64 {
                let a = TAU * (k as f64) / 64.0;
                let p = match plane { 0 => Vector3::new(a.cos(), 0.0, a.sin()), 1 => Vector3::new(a.cos(), a.sin(), 0.0), _ => Vector3::new(0.0, a.sin(), a.cos()) };
                let scr = cam.project(p, rect, scale);
                if let Some(p0) = prev { painter.line_segment([p0, scr], Stroke::new(1.0_f32, Color32::from_gray(75))); }
                prev = Some(scr);
            }
        }
        let (bx0, by0, bz0) = bloch_xyz(psi_0);
        painter.line_segment([center, cam.project(Vector3::new(bx0, bz0, by0), rect, scale)], Stroke::new(1.5_f32, Color32::DARK_GRAY));
        let (bx, by, bz) = bloch_xyz(psi_rot);
        let tip = cam.project(Vector3::new(bx, bz, by), rect, scale);
        painter.line_segment([center, tip], Stroke::new(3.5_f32, Color32::LIGHT_GREEN));
        painter.add(Shape::circle_filled(tip, 5.5_f32, Color32::LIGHT_GREEN));
    }
}
