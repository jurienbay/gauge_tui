use crate::math::{wrap_angle, Complex};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Element {
    Site(usize),
    Link(usize),
}

pub struct Lattice1D {
    pub site_phases: Vec<f64>,
    pub link_angles: Vec<f64>,
}

impl Lattice1D {
    pub fn new(sites: Vec<f64>, links: Vec<f64>) -> Self {
        Self {
            site_phases: sites.into_iter().map(wrap_angle).collect(),
            link_angles: links.into_iter().map(wrap_angle).collect(),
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
}
