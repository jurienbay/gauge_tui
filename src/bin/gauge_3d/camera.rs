use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke};
use nalgebra::{Matrix3, Rotation3, Vector3};
use std::f64::consts::PI;

pub struct Camera3D {
    pub yaw: f64,
    pub pitch: f64,
}

impl Default for Camera3D {
    fn default() -> Self {
        Self { yaw: 0.35, pitch: 0.35 }
    }
}

impl Camera3D {
    pub fn handle_orbit(&mut self, ui: &mut egui::Ui, rect: Rect, id_salt: &str) {
        let resp = ui.interact(rect, ui.id().with(id_salt), Sense::drag());
        if resp.dragged() {
            self.yaw += (resp.drag_delta().x as f64) * 0.01;
            self.pitch = (self.pitch + (resp.drag_delta().y as f64) * 0.01).clamp(-1.3, 1.3);
        }
    }

    pub fn project(&self, p: Vector3<f64>, rect: Rect, scale: f64) -> Pos2 {
        let (cy, sy) = (self.yaw.cos(), self.yaw.sin());
        let (cp, sp) = (self.pitch.cos(), self.pitch.sin());
        let x1 = cy * p.x + sy * p.z;
        let z1 = -sy * p.x + cy * p.z;
        let y2 = cp * p.y - sp * z1;
        let z2 = sp * p.y + cp * z1;
        let persp = 4.2 / (4.2 + z2 * 0.45).max(0.5);
        Pos2::new(
            rect.center().x + (x1 * scale * persp) as f32,
            rect.center().y - (y2 * scale * persp) as f32,
        )
    }
}

pub fn rot3(axis: u8, rad: f64) -> Matrix3<f64> {
    let ax = match axis % 3 {
        0 => Vector3::x_axis(),
        1 => Vector3::y_axis(),
        _ => Vector3::z_axis(),
    };
    Rotation3::from_axis_angle(&ax, rad).into_inner()
}

/// Draw a 3D triangular prism centered at `offset` rotated by `rot_mat`, with vertex numbers `verts`.
pub fn draw_prism(
    painter: &egui::Painter,
    cam: &Camera3D,
    rect: Rect,
    scale: f64,
    offset: Vector3<f64>,
    rot_mat: Matrix3<f64>,
    verts: [u8; 3],
    color: Color32,
) {
    let angles = [PI / 2.0, PI / 2.0 + 2.0 * PI / 3.0, PI / 2.0 + 4.0 * PI / 3.0];
    let r = 0.72;
    let dz = 0.22;

    let mut front = [Pos2::ZERO; 3];
    let mut back = [Pos2::ZERO; 3];
    for i in 0..3 {
        let (vx, vy) = (r * angles[i].cos(), r * angles[i].sin());
        front[i] = cam.project(offset + rot_mat * Vector3::new(vx, vy, dz), rect, scale);
        back[i] = cam.project(offset + rot_mat * Vector3::new(vx, vy, -dz), rect, scale);
    }

    for i in 0..3 {
        let next = (i + 1) % 3;
        painter.line_segment([front[i], front[next]], Stroke::new(2.5_f32, color));
        painter.line_segment([back[i], back[next]], Stroke::new(1.3_f32, Color32::from_gray(110)));
        painter.line_segment([front[i], back[i]], Stroke::new(1.5_f32, Color32::from_gray(130)));

        let lbl_pos = cam.project(
            offset + rot_mat * Vector3::new(1.24 * vx_of(angles[i], r), 1.24 * vy_of(angles[i], r), dz),
            rect,
            scale,
        );
        painter.text(
            lbl_pos,
            egui::Align2::CENTER_CENTER,
            format!("{}", verts[i]),
            egui::FontId::proportional(16.0),
            Color32::WHITE,
        );
    }
}

fn vx_of(a: f64, r: f64) -> f64 { r * a.cos() }
fn vy_of(a: f64, r: f64) -> f64 { r * a.sin() }
