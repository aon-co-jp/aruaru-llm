// Bundled copy of RFold bifurcation.rs v0.2.1 (source of truth: RFold/src/bifurcation.rs).
#![allow(dead_code)]
//! Simulated bifurcation (SB), Rust port of the idea behind the Python libraries `simulated-bifurcation`
//! and `pqblocks-bifurcation` (algorithms: Goto et al., Sci. Adv. 2019 / 2021; heated: Kanao & Goto 2022).
//! Independent implementation, no code copied, no dependencies; NOT Toshiba's SQBM+ and no speed claim.
//! シミュレーテッド分岐(bSB/dSB/加熱)のRust移植。Python版の agents(並列マルチスタート)に当たるものは
//! スレッド並列で実行し、疎行列(CSR)にも対応する。
//!
//! Convention: spins s in {-1,+1}, minimise E(s) = -1/2 s^T J s - h^T s  (J symmetric, zero diagonal).
//! QUBO: minimise x^T Q x, x in {0,1} (converted exactly; the reported value is recomputed from x).
//! Dynamics (symplectic Euler): y += dt * (-(a0 - p(t)) x + c0 (J f(x) + h)); x += dt * a0 * y;
//! f(x) = x (ballistic, bSB) or sign(x) (discrete, dSB); walls at |x| = 1 zero the momentum.
//! "Heated": uniform noise added to y, amplitude `heat` falling linearly to 0 (a simplified version of
//! the published heated SB, not identical to it).

use std::thread;

/// Anything that can multiply a vector: the only operation the loop needs.
pub trait Coupling: Sync {
    fn n(&self) -> usize;
    fn matvec(&self, v: &[f64], out: &mut [f64]);
    /// Standard deviation of all n*n entries (zeros included) — sets the step scale c0.
    fn std(&self) -> f64;
}

/// Dense symmetric matrix, row-major n*n.
#[derive(Clone, Debug)]
pub struct Dense {
    pub n: usize,
    pub a: Vec<f64>,
}

impl Dense {
    pub fn new(n: usize) -> Self {
        Dense { n, a: vec![0.0; n * n] }
    }
    pub fn from_rows(rows: &[Vec<f64>]) -> Self {
        let n = rows.len();
        let mut a = Vec::with_capacity(n * n);
        for r in rows {
            assert_eq!(r.len(), n, "matrix must be square");
            a.extend_from_slice(r);
        }
        Dense { n, a }
    }
}

impl Coupling for Dense {
    fn n(&self) -> usize {
        self.n
    }
    fn matvec(&self, v: &[f64], out: &mut [f64]) {
        for i in 0..self.n {
            let row = &self.a[i * self.n..(i + 1) * self.n];
            let mut s = 0.0;
            for j in 0..self.n {
                s += row[j] * v[j];
            }
            out[i] = s;
        }
    }
    fn std(&self) -> f64 {
        let m = self.a.len() as f64;
        let mean = self.a.iter().sum::<f64>() / m;
        (self.a.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>() / m).sqrt()
    }
}

/// Sparse symmetric matrix in CSR form (for large problems with few non-zeros).
#[derive(Clone, Debug)]
pub struct Csr {
    pub n: usize,
    pub row_ptr: Vec<usize>,
    pub col: Vec<usize>,
    pub val: Vec<f64>,
}

impl Csr {
    /// From (i, j, v) triples; a symmetric matrix needs both (i,j) and (j,i), or use `symmetric_from_edges`.
    pub fn from_triples(n: usize, t: &[(usize, usize, f64)]) -> Self {
        let mut rows: Vec<Vec<(usize, f64)>> = vec![Vec::new(); n];
        for &(i, j, v) in t {
            rows[i].push((j, v));
        }
        let (mut row_ptr, mut col, mut val) = (vec![0], Vec::new(), Vec::new());
        for r in rows {
            for (j, v) in r {
                col.push(j);
                val.push(v);
            }
            row_ptr.push(col.len());
        }
        Csr { n, row_ptr, col, val }
    }
    /// Undirected edges (i, j, w) become J_ij = J_ji = w.
    pub fn symmetric_from_edges(n: usize, e: &[(usize, usize, f64)]) -> Self {
        let mut t = Vec::with_capacity(e.len() * 2);
        for &(i, j, w) in e {
            if i != j {
                t.push((i, j, w));
                t.push((j, i, w));
            }
        }
        Self::from_triples(n, &t)
    }
}

impl Coupling for Csr {
    fn n(&self) -> usize {
        self.n
    }
    fn matvec(&self, v: &[f64], out: &mut [f64]) {
        for i in 0..self.n {
            let mut s = 0.0;
            for k in self.row_ptr[i]..self.row_ptr[i + 1] {
                s += self.val[k] * v[self.col[k]];
            }
            out[i] = s;
        }
    }
    fn std(&self) -> f64 {
        let m = (self.n * self.n) as f64;
        let sum: f64 = self.val.iter().sum();
        let sq: f64 = self.val.iter().map(|x| x * x).sum();
        let mean = sum / m;
        (sq / m - mean * mean).max(0.0).sqrt()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// ballistic: fast, continuous x
    Ballistic,
    /// discrete: sign(x) in the coupling term — "pseudo quantum tunnelling", higher accuracy
    Discrete,
}

#[derive(Clone, Copy, Debug)]
pub struct Params {
    pub mode: Mode,
    pub steps: usize,
    pub dt: f64,
    pub agents: usize,
    pub heat: f64, // 0 = off
    pub seed: u64,
    pub threads: usize, // 0 = all logical cores
}

impl Default for Params {
    fn default() -> Self {
        Params { mode: Mode::Discrete, steps: 1000, dt: 0.5, agents: 128, heat: 0.0, seed: 1, threads: 0 }
    }
}

struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Self {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    fn sym(&mut self, a: f64) -> f64 {
        (self.next() * 2.0 - 1.0) * a
    }
}

/// E(s) = -1/2 s^T J s - h^T s.
pub fn ising_energy<C: Coupling>(j: &C, h: &[f64], s: &[f64]) -> f64 {
    let mut js = vec![0.0; j.n()];
    j.matvec(s, &mut js);
    let mut e = 0.0;
    for i in 0..j.n() {
        e -= 0.5 * s[i] * js[i] + h[i] * s[i];
    }
    e
}

fn one_agent<C: Coupling>(j: &C, h: &[f64], p: &Params, seed: u64) -> (Vec<f64>, f64) {
    let n = j.n();
    let mut r = Rng::new(seed);
    let mut x: Vec<f64> = (0..n).map(|_| r.sym(0.1)).collect();
    let mut y: Vec<f64> = (0..n).map(|_| r.sym(0.1)).collect();
    let sd = j.std();
    let c0 = if sd > 0.0 { 0.5 / (sd * (n as f64).sqrt()) } else { 0.5 };
    let a0 = 1.0;
    let (mut f, mut force) = (vec![0.0; n], vec![0.0; n]);
    for step in 0..p.steps {
        let t = step as f64 / p.steps as f64;
        let pt = a0 * t;
        match p.mode {
            Mode::Ballistic => f.copy_from_slice(&x),
            Mode::Discrete => {
                for i in 0..n {
                    f[i] = if x[i] >= 0.0 { 1.0 } else { -1.0 };
                }
            }
        }
        j.matvec(&f, &mut force);
        let heat = p.heat * (1.0 - t);
        for i in 0..n {
            let mut d = -(a0 - pt) * x[i] + c0 * (force[i] + h[i]);
            if heat > 0.0 {
                d += r.sym(heat);
            }
            y[i] += d * p.dt;
        }
        for i in 0..n {
            x[i] += a0 * y[i] * p.dt;
            if x[i].abs() > 1.0 {
                x[i] = x[i].signum();
                y[i] = 0.0;
            }
        }
    }
    let s: Vec<f64> = x.iter().map(|v| if *v >= 0.0 { 1.0 } else { -1.0 }).collect();
    let e = ising_energy(j, h, &s);
    (s, e)
}

/// Minimise the Ising energy. Returns (spins in {-1,+1}, energy) of the best of `agents` runs.
/// Runs are spread over threads; the result is deterministic for a given seed and agent count.
pub fn sample_ising<C: Coupling>(j: &C, h: &[f64], p: Params) -> (Vec<f64>, f64) {
    assert_eq!(h.len(), j.n(), "h must have n entries");
    let agents = p.agents.max(1);
    let threads = if p.threads == 0 { thread::available_parallelism().map(|n| n.get()).unwrap_or(1) } else { p.threads }.min(agents);
    let mut results: Vec<Option<(Vec<f64>, f64)>> = vec![None; agents];
    thread::scope(|sc| {
        let chunk = (agents + threads - 1) / threads;
        for (ci, slot) in results.chunks_mut(chunk).enumerate() {
            sc.spawn(move || {
                for (k, out) in slot.iter_mut().enumerate() {
                    let idx = ci * chunk + k;
                    *out = Some(one_agent(j, h, &p, p.seed.wrapping_add(idx as u64 * 7919)));
                }
            });
        }
    });
    results
        .into_iter()
        .flatten()
        .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap().then(std::cmp::Ordering::Equal))
        .unwrap()
}

/// QUBO: minimise x^T Q x, x in {0,1}. Q need not be symmetric (it is symmetrised). Returns (x, value).
pub fn sample_qubo(q: &Dense, p: Params) -> (Vec<bool>, f64) {
    let n = q.n;
    let mut sym = vec![0.0; n * n];
    for i in 0..n {
        for j in 0..n {
            sym[i * n + j] = 0.5 * (q.a[i * n + j] + q.a[j * n + i]);
        }
    }
    // x = (s+1)/2:  x^T Q x = 1/4 s^T Q s + 1/2 (Q 1)^T s + const  =>  J_ij = -Q_ij/2 (i != j), h = -Q 1 / 2
    let mut j = Dense::new(n);
    let mut h = vec![0.0; n];
    for a in 0..n {
        let mut rs = 0.0;
        for b in 0..n {
            rs += sym[a * n + b];
            if a != b {
                j.a[a * n + b] = -0.5 * sym[a * n + b];
            }
        }
        h[a] = -0.5 * rs;
    }
    let (s, _) = sample_ising(&j, &h, p);
    let x: Vec<bool> = s.iter().map(|v| *v > 0.0).collect();
    let v = qubo_value(&sym, n, &x);
    (x, v)
}

fn qubo_value(q: &[f64], n: usize, x: &[bool]) -> f64 {
    let mut v = 0.0;
    for i in 0..n {
        if x[i] {
            for j in 0..n {
                if x[j] {
                    v += q[i * n + j];
                }
            }
        }
    }
    v
}

/// Max-cut helper: weights w_ij on undirected edges; returns (side per vertex, cut weight).
/// Cut = sum over edges with different sides = sum w/2 - 1/2 sum w_ij s_i s_j / ... we minimise
/// E = +1/2 s^T W s, i.e. J = -W, so a larger cut means lower energy.
pub fn max_cut(n: usize, edges: &[(usize, usize, f64)], p: Params) -> (Vec<bool>, f64) {
    let mut csr = Csr::symmetric_from_edges(n, edges);
    for v in csr.val.iter_mut() {
        *v = -*v;
    }
    let (s, _) = sample_ising(&csr, &vec![0.0; n], p);
    let side: Vec<bool> = s.iter().map(|v| *v > 0.0).collect();
    let cut: f64 = edges.iter().filter(|(i, j, _)| side[*i] != side[*j]).map(|e| e.2).sum();
    (side, cut)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lcg(seed: &mut u64) -> f64 {
        *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((*seed >> 33) as f64 / (1u64 << 31) as f64) * 2.0 - 1.0
    }

    fn brute_ising(j: &Dense, h: &[f64]) -> f64 {
        let n = j.n;
        let mut best = f64::MAX;
        for m in 0..(1u32 << n) {
            let s: Vec<f64> = (0..n).map(|i| if m >> i & 1 == 1 { 1.0 } else { -1.0 }).collect();
            best = best.min(ising_energy(j, h, &s));
        }
        best
    }

    #[test]
    fn finds_ground_state_of_small_random_ising_in_both_modes() {
        let mut sd = 7;
        for trial in 0..5 {
            let n = 12;
            let mut j = Dense::new(n);
            let mut h = vec![0.0; n];
            for a in 0..n {
                h[a] = 0.3 * lcg(&mut sd);
                for b in a + 1..n {
                    let v = lcg(&mut sd);
                    j.a[a * n + b] = v;
                    j.a[b * n + a] = v;
                }
            }
            let opt = brute_ising(&j, &h);
            for mode in [Mode::Ballistic, Mode::Discrete] {
                let p = Params { mode, agents: 64, steps: 800, seed: 3 + trial, ..Default::default() };
                let (s, e) = sample_ising(&j, &h, p);
                assert_eq!(s.len(), n);
                assert!((e - ising_energy(&j, &h, &s)).abs() < 1e-9);
                assert!(e <= opt + 0.05 * opt.abs() + 1e-9, "{mode:?} trial {trial}: {e} vs optimum {opt}");
            }
        }
    }

    #[test]
    fn qubo_matches_brute_force() {
        let q = Dense::from_rows(&[
            vec![-2.0, 1.0, 0.0, 1.0],
            vec![1.0, -3.0, 2.0, 0.0],
            vec![0.0, 2.0, -2.0, 1.0],
            vec![1.0, 0.0, 1.0, -4.0],
        ]);
        let mut best = f64::MAX;
        for m in 0..16u32 {
            let x: Vec<bool> = (0..4).map(|i| m >> i & 1 == 1).collect();
            best = best.min(qubo_value(&q.a, 4, &x));
        }
        let (x, v) = sample_qubo(&q, Params { agents: 32, ..Default::default() });
        assert!((v - best).abs() < 1e-9, "{x:?} {v} vs {best}");
    }

    #[test]
    fn sparse_equals_dense_matvec_and_energy() {
        let e = [(0, 1, 1.0), (1, 2, -2.0), (0, 3, 0.5)];
        let c = Csr::symmetric_from_edges(4, &e);
        let mut d = Dense::new(4);
        for &(i, j, w) in &e {
            d.a[i * 4 + j] = w;
            d.a[j * 4 + i] = w;
        }
        let v = [1.0, -1.0, 1.0, 1.0];
        let (mut a, mut b) = (vec![0.0; 4], vec![0.0; 4]);
        c.matvec(&v, &mut a);
        d.matvec(&v, &mut b);
        assert_eq!(a, b);
        assert!((c.std() - d.std()).abs() < 1e-12);
    }

    #[test]
    fn max_cut_of_a_cycle_and_triangle() {
        let ring: Vec<(usize, usize, f64)> = (0..6).map(|i| (i, (i + 1) % 6, 1.0)).collect();
        let (_, cut) = max_cut(6, &ring, Params { agents: 32, ..Default::default() });
        assert_eq!(cut, 6.0); // even cycle is bipartite
        let tri = [(0, 1, 1.0), (1, 2, 1.0), (0, 2, 1.0)];
        let (_, cut) = max_cut(3, &tri, Params { agents: 16, ..Default::default() });
        assert_eq!(cut, 2.0);
    }

    #[test]
    fn deterministic_for_a_seed_regardless_of_thread_count() {
        let ring: Vec<(usize, usize, f64)> = (0..10).map(|i| (i, (i + 3) % 10, 1.0 + i as f64 * 0.1)).collect();
        let a = max_cut(10, &ring, Params { agents: 16, threads: 1, seed: 9, ..Default::default() });
        let b = max_cut(10, &ring, Params { agents: 16, threads: 4, seed: 9, ..Default::default() });
        assert_eq!(a, b);
    }

    #[test]
    fn heated_mode_still_returns_valid_spins() {
        let ring: Vec<(usize, usize, f64)> = (0..8).map(|i| (i, (i + 1) % 8, 1.0)).collect();
        let (_, cut) = max_cut(8, &ring, Params { heat: 0.3, agents: 32, ..Default::default() });
        assert!(cut >= 6.0);
    }
}

// ---- RNumPy glue: the solver takes and returns `np::Array` ----

use crate::np::Array;

impl Dense {
    /// Square 2-D `np::Array` -> dense coupling.
    pub fn from_array(a: &Array) -> Result<Dense, String> {
        match a.shape() {
            [r, c] if r == c => Ok(Dense { n: *r, a: a.as_slice().to_vec() }),
            s => Err(format!("need a square 2-D array, got shape {s:?}")),
        }
    }
    pub fn to_array(&self) -> Array {
        Array::from_shape_vec(&[self.n, self.n], self.a.clone()).expect("n*n values")
    }
}

/// QUBO on an `np::Array` (n x n). Returns x as a 0/1 array of length n and the value x^T Q x.
pub fn sample_qubo_array(q: &Array, p: Params) -> Result<(Array, f64), String> {
    let (x, v) = sample_qubo(&Dense::from_array(q)?, p);
    let xs: Vec<f64> = x.iter().map(|b| if *b { 1.0 } else { 0.0 }).collect();
    Ok((Array::from_vec(xs), v))
}

#[cfg(test)]
mod np_tests {
    use super::*;

    #[test]
    fn qubo_array_matches_brute_force_and_np_value() {
        let q = Array::from_rows(&[vec![-3.0, 2.0, 0.0], vec![2.0, -2.0, 1.0], vec![0.0, 1.0, -1.0]]);
        let (x, v) = sample_qubo_array(&q, Params::default()).unwrap();
        // value recomputed with np: x . (Q x)
        let qx = q.dot(&x).unwrap();
        let again = x.dot(&qx).unwrap();
        assert!((again.as_slice()[0] - v).abs() < 1e-9);
        let mut best = f64::MAX;
        for m in 0..8u32 {
            let xv = Array::from_vec((0..3).map(|i| ((m >> i) & 1) as f64).collect());
            let val = xv.dot(&q.dot(&xv).unwrap()).unwrap().as_slice()[0];
            best = best.min(val);
        }
        assert!((v - best).abs() < 1e-9, "{v} vs {best}");
    }

    #[test]
    fn non_square_is_an_error() {
        assert!(sample_qubo_array(&crate::np::zeros(&[2, 3]), Params::default()).is_err());
    }
}
