//! Seeded random numbers (xorshift64*). Deterministic, but NOT NumPy's Mersenne Twister / PCG streams:
//! the same seed gives different numbers than `numpy.random`.
use crate::np::Array;

pub struct Rng(u64);

impl Rng {
    pub fn seed(s: u64) -> Rng {
        Rng(s.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    pub fn next_f64(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
    }
    /// np.random.uniform(low, high, shape)
    pub fn uniform(&mut self, low: f64, high: f64, shape: &[usize]) -> Array {
        let n: usize = shape.iter().product();
        Array::from_shape_vec(shape, (0..n).map(|_| low + (high - low) * self.next_f64()).collect()).unwrap()
    }
    /// np.random.normal(mean, std, shape) via Box-Muller
    pub fn normal(&mut self, mean: f64, std: f64, shape: &[usize]) -> Array {
        let n: usize = shape.iter().product();
        let mut v = Vec::with_capacity(n);
        while v.len() < n {
            let (u1, u2) = (self.next_f64().max(1e-300), self.next_f64());
            let r = (-2.0 * u1.ln()).sqrt();
            v.push(mean + std * r * (std::f64::consts::TAU * u2).cos());
            if v.len() < n {
                v.push(mean + std * r * (std::f64::consts::TAU * u2).sin());
            }
        }
        Array::from_shape_vec(shape, v).unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deterministic_and_in_range() {
        let a = Rng::seed(5).uniform(-0.1, 0.1, &[1000]);
        let b = Rng::seed(5).uniform(-0.1, 0.1, &[1000]);
        assert_eq!(a, b);
        assert!(a.min() >= -0.1 && a.max() < 0.1);
    }
    #[test]
    fn normal_has_roughly_right_moments() {
        let a = Rng::seed(9).normal(2.0, 3.0, &[20000]);
        assert!((a.mean() - 2.0).abs() < 0.1, "{}", a.mean());
        assert!((a.std() - 3.0).abs() < 0.1, "{}", a.std());
    }
}
