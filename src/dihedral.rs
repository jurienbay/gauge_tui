#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct D4 {
    /// Quarter-turns counter-clockwise: 0 = 0°, 1 = 90°, 2 = 180°, 3 = 270°
    pub rot: u8,
    /// false = Front face up, true = Flipped over (reflected across vertical axis)
    pub flipped: bool,
}

impl D4 {
    pub const IDENTITY: Self = Self {
        rot: 0,
        flipped: false,
    };

    pub fn new(rot: u8, flipped: bool) -> Self {
        Self {
            rot: rot % 4,
            flipped,
        }
    }

    /// Encode/decode as a single integer 0..=7 for clean YAML lesson definitions:
    /// 0..=3 => R0, R90, R180, R270 (Front)
    /// 4..=7 => F0, F90, F180, F270 (Flipped)
    pub fn from_code(code: u8) -> Self {
        Self {
            rot: code % 4,
            flipped: (code / 4) % 2 == 1,
        }
    }

    /// Group composition: apply `other` first, then `self` (self * other).
    /// Uses D4 relation: flip * rot = rot^(-1) * flip.
    pub fn mul(self, other: Self) -> Self {
        let r = if self.flipped {
            (self.rot + 4 - (other.rot % 4)) % 4
        } else {
            (self.rot + other.rot) % 4
        };
        Self {
            rot: r,
            flipped: self.flipped ^ other.flipped,
        }
    }

    /// Group inverse g^(-1) such that g * g^(-1) = IDENTITY.
    pub fn inv(self) -> Self {
        if self.flipped {
            // Reflections in D4 are their own inverses!
            self
        } else {
            Self {
                rot: (4 - self.rot) % 4,
                flipped: false,
            }
        }
    }

    /// Short human-readable label (e.g. "R90 ", "F180").
    pub fn label(self) -> &'static str {
        match (self.flipped, self.rot % 4) {
            (false, 0) => "R0  ",
            (false, 1) => "R90 ",
            (false, 2) => "R180",
            (false, 3) => "R270",
            (true, 0) => "F0  ",
            (true, 1) => "F90 ",
            (true, 2) => "F180",
            _ => "F270",
        }
    }

    /// Visual 2x2 corner grid [top-left, top-right, bottom-left, bottom-right]
    /// showing where corners 1, 2, 3, 4 land after applying this D4 symmetry.
    pub fn corners(self) -> [u8; 4] {
        // Base square: TL=1, TR=2, BR=3, BL=4
        let mut c = [1, 2, 3, 4];
        // Rotate counter-clockwise `rot` times
        for _ in 0..(self.rot % 4) {
            c = [c[1], c[2], c[3], c[0]];
        }
        // Horizontal reflection swaps left & right columns
        if self.flipped {
            c = [c[1], c[0], c[3], c[2]];
        }
        // Return in reading order: [TL, TR, BL, BR]
        [c[0], c[1], c[3], c[2]]
    }

    /// Number of mismatched corners (0..=4) between two square orientations.
    pub fn corner_mismatch(self, other: Self) -> usize {
        self.corners()
            .iter()
            .zip(other.corners())
            .filter(|(a, b)| *a != b)
            .count()
    }
}

pub struct DihedralRing {
    pub sites: Vec<D4>,
    pub links: Vec<D4>,
}

impl DihedralRing {
    pub fn from_codes(site_codes: &[u8], link_codes: &[u8]) -> Self {
        Self {
            sites: site_codes.iter().map(|&c| D4::from_code(c)).collect(),
            links: link_codes.iter().map(|&c| D4::from_code(c)).collect(),
        }
    }

    pub fn len(&self) -> usize {
        self.sites.len()
    }

    /// Rotate a single site or link by +90° or -90°.
    pub fn rotate_item(&mut self, cursor: usize, dir: i8) {
        let idx = cursor / 2;
        let step = if dir >= 0 { 1 } else { 3 };
        if cursor % 2 == 0 {
            self.sites[idx].rot = (self.sites[idx].rot + step) % 4;
        } else {
            self.links[idx].rot = (self.links[idx].rot + step) % 4;
        }
    }

    /// Flip (reflect) the selected site or link tile over.
    pub fn flip_item(&mut self, cursor: usize) {
        let idx = cursor / 2;
        if cursor % 2 == 0 {
            self.sites[idx].flipped = !self.sites[idx].flipped;
        } else {
            self.links[idx].flipped = !self.links[idx].flipped;
        }
    }

    /// True non-Abelian local gauge transformation at site `i` by group element `g`:
    ///   s_i     -> g * s_i
    ///   U_i     -> U_i * g^(-1)   (outgoing link from i to i+1)
    ///   U_{i-1} -> g * U_{i-1}    (incoming link from i-1 to i)
    pub fn local_gauge_transform(&mut self, i: usize, g: D4) {
        let n = self.len();
        let prev = (i + n - 1) % n;
        self.sites[i] = g.mul(self.sites[i]);
        self.links[i] = self.links[i].mul(g.inv());
        self.links[prev] = g.mul(self.links[prev]);
    }

    /// Axial gauge-fix links U_0 .. U_{N-2} to IDENTITY, concentrating loop holonomy in U_{N-1}.
    pub fn axial_gauge_fix(&mut self) {
        for i in 0..(self.len() - 1) {
            let g = self.links[i].inv();
            self.local_gauge_transform(i + 1, g);
        }
    }

    /// Naive corner mismatches across all neighbors (ignores link rules).
    pub fn naive_mismatch(&self) -> usize {
        let n = self.len();
        (0..n)
            .map(|i| {
                let next = (i + 1) % n;
                self.sites[i].corner_mismatch(self.sites[next])
            })
            .sum()
    }

    /// Covariant corner mismatches: compares U_i * s_i with s_{i+1}.
    pub fn covariant_mismatch(&self) -> usize {
        let n = self.len();
        (0..n)
            .map(|i| {
                let next = (i + 1) % n;
                let transported = self.links[i].mul(self.sites[i]);
                transported.corner_mismatch(self.sites[next])
            })
            .sum()
    }

    /// Closed-loop holonomy W = U_{N-1} * ... * U_1 * U_0 around the ring.
    pub fn loop_holonomy(&self) -> D4 {
        self.links
            .iter()
            .fold(D4::IDENTITY, |acc, &u| u.mul(acc))
    }
}
