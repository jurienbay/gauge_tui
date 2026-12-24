use crate::math::Complex;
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
    pub fn mul(self, b: Self) -> Self {
        // Because U = q0*I - i*(q_vec . sigma), (-i sigma_j)(-i sigma_k) = -delta_jk I + eps_jkl (-i sigma_l)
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

    /// Action of 2x2 unitary matrix U on a 2-component spinor |psi>.
    pub fn act(self, psi: Spinor) -> Spinor {
        // U = [[q0 - i*q3, -q2 - i*q1], [q2 - i*q1, q0 + i*q3]]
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
        let ax = self.q1.abs();
        let ay = self.q2.abs();
        let az = self.q3.abs();
        let label = if ax > 0.92 * sin_half {
            "Rx "
        } else if ay > 0.92 * sin_half {
            "Ry "
        } else if az > 0.92 * sin_half {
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

pub struct Su2Ring {
    pub sites: Vec<Spinor>,
    pub links: Vec<Su2>,
    /// Active Pauli generator axis selected for manual tweaks (0=X, 1=Y, 2=Z).
    pub active_axis: u8,
}

impl Su2Ring {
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
            active_axis: 0, // Start on Pauli-X
        }
    }

    pub fn len(&self) -> usize {
        self.sites.len()
    }

    pub fn cycle_axis(&mut self) {
        self.active_axis = (self.active_axis + 1) % 3;
    }

    pub fn axis_name(&self) -> &'static str {
        match self.active_axis % 3 {
            0 => "σ_x (X)",
            1 => "σ_y (Y)",
            _ => "σ_z (Z)",
        }
    }

    /// Rotate selected site spinor or link matrix around `active_axis` by `delta` radians.
    pub fn rotate_selected(&mut self, cursor: usize, delta: f64) {
        let idx = cursor / 2;
        let rot = Su2::rot_axis(self.active_axis, delta);
        if cursor % 2 == 0 {
            self.sites[idx] = rot.act(self.sites[idx]);
        } else {
            self.links[idx] = rot.mul(self.links[idx]);
        }
    }

    /// Non-Abelian local SU(2) gauge transformation at site `i` by G in SU(2):
    ///   psi_i   -> G * psi_i
    ///   U_i     -> U_i * G^\dagger
    ///   U_{i-1} -> G * U_{i-1}
    pub fn local_gauge_transform(&mut self, i: usize, g: Su2) {
        let n = self.len();
        let prev = (i + n - 1) % n;
        self.sites[i] = g.act(self.sites[i]);
        self.links[i] = self.links[i].mul(g.dagger());
        self.links[prev] = g.mul(self.links[prev]);
    }

    /// Axial gauge-fix links U_0 .. U_{N-2} to I, concentrating non-Abelian holonomy onto U_{N-1}.
    pub fn axial_gauge_fix(&mut self) {
        for i in 0..(self.len() - 1) {
            let g = self.links[i].dagger();
            self.local_gauge_transform(i + 1, g);
        }
    }

    /// Naive spinor tension: sum ||psi_{i+1} - psi_i||^2 (breaks under local SU(2) rotations).
    pub fn naive_tension(&self) -> f64 {
        let n = self.len();
        (0..n)
            .map(|i| {
                let next = (i + 1) % n;
                self.sites[next].dist_sq(self.sites[i])
            })
            .sum()
    }

    /// Covariant spinor tension: sum ||psi_{i+1} - U_i * psi_i||^2 (100% SU(2) gauge invariant!).
    pub fn covariant_tension(&self) -> f64 {
        let n = self.len();
        (0..n)
            .map(|i| {
                let next = (i + 1) % n;
                let transported = self.links[i].act(self.sites[i]);
                self.sites[next].dist_sq(transported)
            })
            .sum()
    }

    /// Closed-loop Wilson holonomy matrix W = U_{N-1} * ... * U_1 * U_0 in SU(2).
    pub fn loop_holonomy(&self) -> Su2 {
        self.links
            .iter()
            .fold(Su2::IDENTITY, |acc, &u| u.mul(acc))
    }
}
