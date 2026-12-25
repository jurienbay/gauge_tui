use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};
use num_complex::Complex64;

#[derive(PartialEq, Eq, Clone, Copy)]
pub enum FieldPreset {
    FlatVacuum,
    PureGaugeScramble,
    MagneticSolenoid,
}

pub struct BeamTab {
    nx: usize,
    ny: usize,
    psi: Vec<Complex64>,
    ax: Vec<f64>,
    ay: Vec<f64>,
    preset: FieldPreset,
    flux_strength: f64,
    playing: bool,
    trail: Vec<Pos2>,
}

impl Default for BeamTab {
    fn default() -> Self {
        let mut tab = Self {
            nx: 34,
            ny: 22,
            psi: vec![Complex64::new(0.0, 0.0); 34 * 22],
            ax: vec![0.0; 34 * 22],
            ay: vec![0.0; 34 * 22],
            preset: FieldPreset::MagneticSolenoid,
            flux_strength: 1.35,
            playing: true,
            trail: Vec::new(),
        };
        tab.apply_preset(FieldPreset::MagneticSolenoid, 1.35);
        tab.reset_wavepacket();
        tab
    }
}

impl BeamTab {
    fn reset_wavepacket(&mut self) {
        let x0 = 4.5;
        let y0 = (self.ny as f64) * 0.5;
        let sigma = 2.1;
        let kx = 1.25;
        let mut norm_sq = 0.0;

        for y in 0..self.ny {
            for x in 0..self.nx {
                let dx = (x as f64) - x0;
                let dy = (y as f64) - y0;
                let env = (-0.5 * (dx * dx + dy * dy) / (sigma * sigma)).exp();
                let val = Complex64::from_polar(env, kx * dx);
                self.psi[y * self.nx + x] = val;
                norm_sq += val.norm_sqr();
            }
        }
        let inv_n = 1.0 / norm_sq.sqrt().max(1e-12);
        for z in &mut self.psi {
            *z *= inv_n;
        }
        self.trail.clear();
    }

    fn apply_preset(&mut self, preset: FieldPreset, flux: f64) {
        self.preset = preset;
        self.flux_strength = flux;
        self.ax.fill(0.0);
        self.ay.fill(0.0);

        match preset {
            FieldPreset::FlatVacuum => {}
            FieldPreset::PureGaugeScramble => {
                // Pure gauge: A_x = θ(x+1,y) - θ(x,y), A_y = θ(x,y+1) - θ(x,y) => F_xy = 0 everywhere!
                let theta = |x: usize, y: usize| -> f64 {
                    1.7 * ((x as f64) * 0.85).sin() * ((y as f64) * 0.95).cos()
                };
                for y in 0..self.ny {
                    for x in 0..self.nx {
                        if x + 1 < self.nx {
                            self.ax[y * self.nx + x] = theta(x + 1, y) - theta(x, y);
                        }
                        if y + 1 < self.ny {
                            self.ay[y * self.nx + x] = theta(x, y + 1) - theta(x, y);
                        }
                    }
                }
            }
            FieldPreset::MagneticSolenoid => {
                // Localized magnetic flux column F_xy(x, y) in Landau gauge A_y(x, y)
                let cx = (self.nx as f64) * 0.48;
                let cy = (self.ny as f64) * 0.50;
                let r_core = 3.2;
                for y in 0..self.ny {
                    let mut cum_b = 0.0;
                    for x in 0..self.nx {
                        let dx = (x as f64) - cx;
                        let dy = (y as f64) - cy;
                        let b_xy = (flux * 0.32) * (-(dx * dx + dy * dy) / (r_core * r_core)).exp();
                        cum_b += b_xy;
                        self.ay[y * self.nx + x] = cum_b;
                    }
                }
            }
        }
    }

    /// Plaquette curl F_xy(x, y) = A_x(x, y) + A_y(x+1, y) - A_x(x, y+1) - A_y(x, y).
    fn plaquette_curl(&self, x: usize, y: usize) -> f64 {
        if x + 1 >= self.nx || y + 1 >= self.ny {
            return 0.0;
        }
        let idx = y * self.nx + x;
        self.ax[idx] + self.ay[idx + 1] - self.ax[idx + self.nx] - self.ay[idx]
    }

    /// Peierls gauge-covariant tight-binding evolution step.
    fn step(&mut self, dt: f64) {
        let mut next = self.psi.clone();
        let minus_i_dt = Complex64::new(0.0, -dt);

        for y in 1..(self.ny - 1) {
            for x in 1..(self.nx - 1) {
                let idx = y * self.nx + x;
                let u_right = Complex64::from_polar(1.0, -self.ax[idx]);
                let u_left = Complex64::from_polar(1.0, self.ax[idx - 1]);
                let u_up = Complex64::from_polar(1.0, -self.ay[idx]);
                let u_down = Complex64::from_polar(1.0, self.ay[idx - self.nx]);

                let laplacian = u_right * self.psi[idx + 1]
                    + u_left * self.psi[idx - 1]
                    + u_up * self.psi[idx + self.nx]
                    + u_down * self.psi[idx - self.nx]
                    - self.psi[idx] * 4.0;

                next[idx] = self.psi[idx] - minus_i_dt * laplacian;
            }
        }

        let norm = next.iter().map(|z| z.norm_sqr()).sum::<f64>().sqrt().max(1e-12);
        for z in &mut next {
            *z /= norm;
        }
        self.psi = next;
    }

    fn centroid(&self) -> (f64, f64) {
        let (mut sx, mut sy, mut w) = (0.0, 0.0, 0.0);
        for y in 0..self.ny {
            for x in 0..self.nx {
                let p = self.psi[y * self.nx + x].norm_sqr();
                sx += (x as f64) * p;
                sy += (y as f64) * p;
                w += p;
            }
        }
        if w > 1e-9 { (sx / w, sy / w) } else { (0.0, 0.0) }
    }

    pub fn update(&mut self, ctx: &egui::Context) {
        if self.playing {
            for _ in 0..4 {
                self.step(0.045);
            }
            let (cx, cy) = self.centroid();
            self.trail.push(Pos2::new(cx as f32, cy as f32));
            if cx > (self.nx as f64) - 4.5 {
                self.reset_wavepacket();
            }
            ctx.request_repaint();
        }

        egui::TopBottomPanel::top("tab4_controls").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.label("Gauge Field:");
                let mut changed = false;
                changed |= ui
                    .selectable_value(&mut self.preset, FieldPreset::FlatVacuum, "1. Flat Vacuum (A=0, F_xy=0)")
                    .clicked();
                changed |= ui
                    .selectable_value(
                        &mut self.preset,
                        FieldPreset::PureGaugeScramble,
                        "2. Pure Gauge Scramble (A≠0, F_xy=0 — Straight!)",
                    )
                    .clicked();
                changed |= ui
                    .selectable_value(
                        &mut self.preset,
                        FieldPreset::MagneticSolenoid,
                        "3. Magnetic Solenoid (F_xy≠0 — Deflects!)",
                    )
                    .clicked();

                if self.preset == FieldPreset::MagneticSolenoid {
                    ui.separator();
                    changed |= ui
                        .add(egui::Slider::new(&mut self.flux_strength, -2.5..=2.5).text("Field B_z"))
                        .changed();
                }

                if changed {
                    self.apply_preset(self.preset, self.flux_strength);
                    self.reset_wavepacket();
                }

                ui.separator();
                if ui.button(if self.playing { "⏸ Pause" } else { "▶ Play" }).clicked() {
                    self.playing = !self.playing;
                }
                if ui.button("↺ Relaunch").clicked() {
                    self.reset_wavepacket();
                }
            });
            ui.add_space(4.0);
        });

        egui::TopBottomPanel::bottom("tab4_lesson").show(ctx, |ui| {
            ui.add_space(6.0);
            let (cx, cy) = self.centroid();
            let dy = cy - (self.ny as f64) * 0.5;
            let msg = match self.preset {
                FieldPreset::FlatVacuum => {
                    "Flat Vacuum: F_xy = 0 everywhere → zero Lorentz force, wavepacket travels straight (Δy = 0)."
                }
                FieldPreset::PureGaugeScramble => {
                    "Pure Gauge Illusion: Every link A_x, A_y is wildly non-zero, yet F_xy = 0 → beam travels 100% straight!"
                }
                FieldPreset::MagneticSolenoid => {
                    "Curvature F_xy ≠ 0: Peierls phases e^(−iA) bend the wavepacket via constructive/destructive interference!"
                }
            };
            ui.colored_label(
                Color32::LIGHT_BLUE,
                format!(
                    "Beam Centroid: (x={:4.1}, y={:4.1})  |  Vertical Deflection Δy = {:+.2} sites  |  {}",
                    cx, cy, dy, msg
                ),
            );
            ui.add_space(6.0);
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            let rect = ui.available_rect_before_wrap();
            let painter = ui.painter();
            painter.rect_stroke(rect, 6.0_f32, Stroke::new(1.0_f32, Color32::DARK_GRAY));

            let cell_w = rect.width() / (self.nx as f32);
            let cell_h = rect.height() / (self.ny as f32);
            let max_p = self.psi.iter().map(|z| z.norm_sqr()).fold(1e-6_f64, f64::max);

            for y in 0..self.ny {
                for x in 0..self.nx {
                    let sx = rect.min.x + (x as f32) * cell_w;
                    let sy = rect.max.y - ((y + 1) as f32) * cell_h;
                    let cell_rect = Rect::from_min_size(Pos2::new(sx, sy), Vec2::new(cell_w, cell_h));

                    let prob = (self.psi[y * self.nx + x].norm_sqr() / max_p).sqrt();
                    let curl = self.plaquette_curl(x, y);

                    let b_tint = (curl.abs() * 140.0).min(130.0) as u8;
                    let bg = if curl > 0.01 {
                        Color32::from_rgb(b_tint, 20, 40)
                    } else if curl < -0.01 {
                        Color32::from_rgb(20, 50, b_tint)
                    } else {
                        Color32::from_rgb(14, 18, 26)
                    };

                    let p_glow = (prob * 255.0).min(255.0) as u8;
                    let fill = Color32::from_rgb(
                        bg.r().saturating_add((p_glow as f32 * 0.95) as u8),
                        bg.g().saturating_add((p_glow as f32 * 0.90) as u8),
                        bg.b().saturating_add((p_glow as f32 * 0.35) as u8),
                    );
                    painter.rect_filled(cell_rect, 0.0_f32, fill);
                }
            }

            let mid_y = rect.center().y;
            painter.line_segment(
                [Pos2::new(rect.min.x, mid_y), Pos2::new(rect.max.x, mid_y)],
                Stroke::new(1.0_f32, Color32::from_gray(85)),
            );

            for win in self.trail.windows(2) {
                let p0 = Pos2::new(
                    rect.min.x + (win[0].x + 0.5) * cell_w,
                    rect.max.y - (win[0].y + 0.5) * cell_h,
                );
                let p1 = Pos2::new(
                    rect.min.x + (win[1].x + 0.5) * cell_w,
                    rect.max.y - (win[1].y + 0.5) * cell_h,
                );
                painter.line_segment([p0, p1], Stroke::new(2.5_f32, Color32::LIGHT_GREEN));
            }
        });
    }
}
