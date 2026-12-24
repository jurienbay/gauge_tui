use crate::math::{wrap_angle, Complex};
use std::f64::consts::PI;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Element {
    Site(usize),
    Link(usize),
}

pub struct Lattice1D {
    pub site_phases: Vec<f64>,
    pub link_angles: Vec<f64>,
    pub wave_time: f64,
    pub wave_playing: bool,
}

impl Lattice1D {
    pub fn new(sites: Vec<f64>, links: Vec<f64>) -> Self {
        Self {
            site_phases: sites.into_iter().map(wrap_angle).collect(),
            link_angles: links.into_iter().map(wrap_angle).collect(),
            wave_time: 0.0,
            wave_playing: false,
        }
    }

    pub fn len(&self) -> usize {
        self.site_phases.len()
    }

    pub fn adjust(&mut self, target: Element, delta: f64) {
        match target {
            Element::Site(i) => self.site_phases[i] = wrap_angle(self.site_phases[i] + delta),
            Element::Link(i) => self.link_angles[i] = wrap_angle(self.link_angles[i] + delta),
        }
    }

    pub fn toggle_wave(&mut self) {
        self.wave_playing = !self.wave_playing;
    }

    pub fn tick_wave(&mut self, dt: f64) {
        if self.wave_playing {
            self.wave_time += dt;
        }
    }

    /// True local gauge transformation at site `i` by angle `alpha`:
    /// Rotates matter at `i` AND updates both neighboring links so physics stays unchanged.
    pub fn local_gauge_twist(&mut self, i: usize, alpha: f64) {
        let n = self.len();
        let prev = (i + n - 1) % n;
        self.site_phases[i] = wrap_angle(self.site_phases[i] + alpha);
        self.link_angles[i] = wrap_angle(self.link_angles[i] - alpha);
        self.link_angles[prev] = wrap_angle(self.link_angles[prev] + alpha);
    }

    /// Gauges away links 0..N-2, concentrating all physical flux onto link N-1.
    pub fn axial_gauge_fix(&mut self) {
        for i in 0..(self.len() - 1) {
            let needed = self.link_angles[i];
            self.local_gauge_twist(i + 1, -needed);
        }
    }

    /// Naive comparison: ignores link bridges between sites.
    pub fn naive_tension(&self) -> f64 {
        let n = self.len();
        (0..n)
            .map(|x| {
                let next = (x + 1) % n;
                let p1 = Complex::from_polar(1.0, self.site_phases[next]);
                let p0 = Complex::from_polar(1.0, self.site_phases[x]);
                p1.sub(p0).norm_sq()
            })
            .sum()
    }

    /// Gauge-covariant comparison: translates neighbor through link U = e^(-i A_x).
    pub fn covariant_tension(&self) -> f64 {
        let n = self.len();
        (0..n)
            .map(|x| {
                let next = (x + 1) % n;
                let u = Complex::from_polar(1.0, -self.link_angles[x]);
                let p1 = Complex::from_polar(1.0, self.site_phases[next]);
                let p0 = Complex::from_polar(1.0, self.site_phases[x]);
                u.mul(p1).sub(p0).norm_sq()
            })
            .sum()
    }

    /// Closed-loop holonomy (magnetic flux trapped inside the ring).
    pub fn net_flux(&self) -> f64 {
        let w = self
            .link_angles
            .iter()
            .fold(Complex::from_polar(1.0, 0.0), |acc, &a| {
                acc.mul(Complex::from_polar(1.0, -a))
            });
        -w.arg()
    }

    /// Two-path Aharonov-Bohm interference around the ring from S0 to every site `x`:
    /// - Clockwise path:         0 -> 1 -> ... -> x   (picks up phase -sum_{k<x} A_k)
    /// - Counter-clockwise path: 0 -> N-1 -> ... -> x (picks up phase +sum_{k>=x} A_k)
    /// Their relative phase difference at every site equals the enclosed flux Φ!
    /// Notice: |psi_x|^2 is 100% gauge-invariant under [g] and [f]!
    pub fn wave_probabilities(&self) -> Vec<f64> {
        let n = self.len();
        // Animated traveling envelope moving from source S0 toward opposite detector S_{N/2}
        let pulse_center = (self.wave_time * 2.2) % ((n as f64 / 2.0) + 1.5);

        (0..n)
            .map(|x| {
                let dist_cw = x as f64;
                let dist_ccw = ((n - x) % n) as f64;

                // Envelope weight along each arm (1.0 when wave_playing is paused so steady interference is crystal clear)
                let (env_cw, env_ccw) = if self.wave_playing {
                    let w1 = (-0.8 * (dist_cw - pulse_center).powi(2)).exp();
                    let w2 = (-0.8 * (dist_ccw - pulse_center).powi(2)).exp();
                    (w1, w2)
                } else {
                    (1.0, 1.0)
                };

                // Parallel transport along clockwise path (0 -> x)
                let phase_cw: f64 = -(0..x).map(|k| self.link_angles[k]).sum::<f64>();
                // Parallel transport along counter-clockwise path (0 -> N-1 -> ... -> x)
                let phase_ccw: f64 = (x..n).map(|k| self.link_angles[k]).sum::<f64>();

                let amp_cw = Complex::from_polar(0.5 * env_cw, phase_cw);
                let amp_ccw = Complex::from_polar(0.5 * env_ccw, phase_ccw);

                let total = Complex {
                    re: amp_cw.re + amp_ccw.re,
                    im: amp_cw.im + amp_ccw.im,
                };
                total.norm_sq().clamp(0.0, 1.0)
            })
            .collect()
    }

    /// Steady-state interference intensity at the opposite detector S_{N/2} = cos^2(Φ / 2).
    pub fn detector_visibility(&self) -> f64 {
        let phi = self.net_flux();
        (0.5 * phi).cos().powi(2)
    }

    /// Convenience helper: set uniform links so net flux equals `target_flux` (in [0, PI]).
    pub fn set_uniform_flux(&mut self, target_flux: f64) {
        let per_link = target_flux.clamp(0.0, PI) / (self.len() as f64);
        for a in &mut self.link_angles {
            *a = per_link;
        }
    }
}
