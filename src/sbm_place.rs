//! Simulated Bifurcation Machine (SBM) — a classical "quantum-inspired" Ising/QUBO solver.
//! シミュレーテッド分岐マシン(東芝の疑似量子コンピューターと同じ考え方の古典計算)。
//!
//! Idea source: Goto et al., "Combinatorial optimization by simulating adiabatic bifurcations in
//! nonlinear Hamiltonian systems" (Science Advances 2019) and "High-performance combinatorial
//! optimization based on classical mechanics" (Science Advances 2021, ballistic SB). This is an
//! independent Rust implementation of the published algorithm (no code copied); it is NOT Toshiba's
//! product (SQBM+) and makes no claim of matching its speed.
//!
//! Use in aruaru-llm (same code as x3mem/src/sbm.rs): choose which layers / pages stay in fast memory under a capacity limit
//! (`place_layers`). Pure Rust, no dependencies, deterministic for a given seed.

/// Dense symmetric QUBO: minimise f(x) = sum_ij q[i][j] x_i x_j, x in {0,1}. Diagonal = linear terms.
#[derive(Clone, Debug)]
pub struct Qubo {
    pub n: usize,
    pub q: Vec<f64>, // n*n, symmetric
}

impl Qubo {
    pub fn new(n: usize) -> Self {
        Qubo { n, q: vec![0.0; n * n] }
    }
    /// Add `v` to the term x_i x_j (i == j: linear). Stored symmetrically (half each way for i != j).
    pub fn add(&mut self, i: usize, j: usize, v: f64) {
        if i == j {
            self.q[i * self.n + i] += v;
        } else {
            self.q[i * self.n + j] += v / 2.0;
            self.q[j * self.n + i] += v / 2.0;
        }
    }
    pub fn eval(&self, x: &[bool]) -> f64 {
        let mut s = 0.0;
        for i in 0..self.n {
            if !x[i] {
                continue;
            }
            for j in 0..self.n {
                if x[j] {
                    s += self.q[i * self.n + j];
                }
            }
        }
        s
    }
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Params {
    pub steps: usize,
    pub restarts: usize,
    pub dt: f64,
    pub seed: u64,
}
impl Default for Params {
    fn default() -> Self {
        Params { steps: 1000, restarts: 16, dt: 0.5, seed: 0x9E3779B97F4A7C15 }
    }
}

/// One-flip steepest-descent polish (cheap, keeps the result a local optimum).
fn polish(p: &Qubo, x: &mut [bool]) {
    let n = p.n;
    loop {
        let mut best = (0.0, usize::MAX);
        for i in 0..n {
            // delta of flipping i
            let mut r = 0.0;
            for j in 0..n {
                if j != i && x[j] {
                    r += 2.0 * p.q[i * n + j];
                }
            }
            r += p.q[i * n + i];
            let d = if x[i] { -r } else { r };
            if d < best.0 - 1e-12 {
                best = (d, i);
            }
        }
        if best.1 == usize::MAX {
            break;
        }
        x[best.1] = !x[best.1];
    }
}

/// Ballistic simulated bifurcation with restarts + local polish. Returns (best x, f(x)).
pub fn solve(p: &Qubo, prm: Params) -> (Vec<bool>, f64) {
    let n = p.n;
    if n == 0 {
        return (vec![], 0.0);
    }
    // Ising form: x=(1+s)/2 -> E(s) = s^T Q s / 4 + (rowsum/2)·s + const. Force F = -dE/ds.
    let rowsum: Vec<f64> = (0..n).map(|i| (0..n).map(|j| p.q[i * n + j]).sum()).collect();
    let mut sq = 0.0;
    let mut cnt = 0.0;
    for i in 0..n {
        for j in 0..n {
            if i != j {
                sq += (p.q[i * n + j] / 2.0).powi(2);
                cnt += 1.0;
            }
        }
    }
    let rms = if cnt > 0.0 { (sq / cnt).sqrt() } else { 1.0 }.max(1e-12);
    let c0 = 0.5 / (rms * (n as f64).sqrt());
    let a0 = 1.0;
    let mut rng = Rng(prm.seed | 1);
    let mut best_x = vec![false; n];
    let mut best_f = f64::INFINITY;
    let mut x = vec![0.0f64; n];
    let mut y = vec![0.0f64; n];
    let mut f = vec![0.0f64; n];
    for _ in 0..prm.restarts.max(1) {
        for i in 0..n {
            x[i] = 0.02 * (rng.next() - 0.5);
            y[i] = 0.02 * (rng.next() - 0.5);
        }
        for t in 0..prm.steps {
            let a = a0 * t as f64 / prm.steps as f64;
            for i in 0..n {
                let mut s = rowsum[i];
                for j in 0..n {
                    if j != i {
                        s += p.q[i * n + j] * x[j];
                    }
                }
                f[i] = -0.5 * s;
            }
            for i in 0..n {
                y[i] += (-(a0 - a) * x[i] + c0 * f[i]) * prm.dt;
                x[i] += a0 * y[i] * prm.dt;
                if x[i].abs() > 1.0 {
                    x[i] = x[i].signum();
                    y[i] = 0.0;
                }
            }
        }
        let mut xb: Vec<bool> = x.iter().map(|v| *v > 0.0).collect();
        polish(p, &mut xb);
        let fv = p.eval(&xb);
        if fv < best_f {
            best_f = fv;
            best_x = xb;
        }
    }
    (best_x, best_f)
}

/// Layer placement: pick which layers stay in the fast tier (VRAM/RAM) under `cap` (same unit as size).
/// `value[i]` = time saved per pass by keeping layer i resident; `pair_bonus` = extra saving when layer i
/// and i+1 are both resident (a contiguous resident run streams without a seek).
/// Returns resident flags. Capacity is a quadratic penalty, then repaired greedily so it is always respected.
pub fn place_layers(size: &[f64], value: &[f64], cap: f64, pair_bonus: f64, prm: Params) -> Vec<bool> {
    let n = size.len();
    assert_eq!(n, value.len());
    let vmax = value.iter().cloned().fold(1e-9, f64::max);
    let scale = cap.max(1e-9);
    let pen = 2.0 * vmax; // penalty weight on (sum s x/cap - 1)^2
    let mut q = Qubo::new(n);
    for i in 0..n {
        q.add(i, i, -value[i]);
        if i + 1 < n {
            q.add(i, i + 1, -pair_bonus);
        }
    }
    // pen * (sum a_i x_i - 1)^2 with a_i = size_i/cap  (x^2 = x)
    for i in 0..n {
        let ai = size[i] / scale;
        q.add(i, i, pen * (ai * ai - 2.0 * ai));
        for j in i + 1..n {
            q.add(i, j, pen * 2.0 * ai * size[j] / scale);
        }
    }
    let (mut x, _) = solve(&q, prm);
    // repair: drop least valuable-per-size until it fits, then fill greedily
    let used = |x: &[bool]| (0..n).filter(|&i| x[i]).map(|i| size[i]).sum::<f64>();
    while used(&x) > cap {
        let k = (0..n).filter(|&i| x[i]).min_by(|&a, &b| (value[a] / size[a]).partial_cmp(&(value[b] / size[b])).unwrap());
        match k {
            Some(k) => x[k] = false,
            None => break,
        }
    }
    let mut order: Vec<usize> = (0..n).filter(|&i| !x[i]).collect();
    order.sort_by(|&a, &b| (value[b] / size[b]).partial_cmp(&(value[a] / size[a])).unwrap());
    for i in order {
        if used(&x) + size[i] <= cap {
            x[i] = true;
        }
    }
    x
}

/// Total saved time of a placement (same objective as the QUBO, without the penalty).
pub fn placement_value(x: &[bool], value: &[f64], pair_bonus: f64) -> f64 {
    let mut v = 0.0;
    for i in 0..x.len() {
        if x[i] {
            v += value[i];
            if i + 1 < x.len() && x[i + 1] {
                v += pair_bonus;
            }
        }
    }
    v
}


// ---------------------------------------------------------------------------------------------
// Engram-style placement (DeepSeek, arXiv 2601.07372 "Conditional Memory via Scalable Lookup").
// Engram's lookup tables are addressed deterministically from token ids, so they need not sit in
// VRAM: they can live in host RAM or on disk and be prefetched. This planner is an independent,
// simplified sketch of that idea for loading ordinary models; it does NOT implement Engram itself
// and nothing here is measured. 実測はまだ無い。
// ---------------------------------------------------------------------------------------------

/// Where one tensor group lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    Vram,
    Ram,
    Disk,
}

/// A tensor group. `lookup` = read by index from token ids (embedding / n-gram tables: a few rows per
/// token, so it is cheap to leave in slow memory); otherwise dense (every row used each step).
#[derive(Clone, Debug)]
pub struct Group {
    pub name: String,
    pub bytes: f64,
    pub lookup: bool,
}

/// Plan: dense groups compete for VRAM through the SBM placement (value = bytes, so hot dense data
/// wins), lookup groups go to RAM first, then disk. Dense groups that miss VRAM go to RAM, then disk.
pub fn plan_tiers(groups: &[Group], vram: f64, ram: f64, prm: Params) -> Vec<Tier> {
    let n = groups.len();
    let mut tier = vec![Tier::Disk; n];
    let dense: Vec<usize> = (0..n).filter(|&i| !groups[i].lookup).collect();
    let size: Vec<f64> = dense.iter().map(|&i| groups[i].bytes.max(1.0)).collect();
    let value: Vec<f64> = size.clone();
    let x = place_layers(&size, &value, vram, 0.0, prm);
    let mut ram_left = ram;
    for (k, &i) in dense.iter().enumerate() {
        if x[k] {
            tier[i] = Tier::Vram;
        }
    }
    // dense overflow first (read every step), then lookup tables
    let mut rest: Vec<usize> = dense.iter().cloned().filter(|&i| tier[i] != Tier::Vram).collect();
    rest.extend((0..n).filter(|&i| groups[i].lookup));
    for i in rest {
        if groups[i].bytes <= ram_left {
            tier[i] = Tier::Ram;
            ram_left -= groups[i].bytes;
        }
    }
    tier
}

#[cfg(test)]
mod engram_tests {
    use super::*;

    #[test]
    fn lookup_tables_leave_vram_to_dense_layers() {
        let g = vec![
            Group { name: "embed".into(), bytes: 40.0, lookup: true },
            Group { name: "l0".into(), bytes: 10.0, lookup: false },
            Group { name: "l1".into(), bytes: 10.0, lookup: false },
            Group { name: "l2".into(), bytes: 10.0, lookup: false },
        ];
        let t = plan_tiers(&g, 30.0, 60.0, Params::default());
        assert_eq!(t[0], Tier::Ram);
        assert!(t[1..].iter().all(|&x| x == Tier::Vram));
    }

    #[test]
    fn overflow_goes_to_disk_when_ram_is_short() {
        let g = vec![
            Group { name: "embed".into(), bytes: 40.0, lookup: true },
            Group { name: "l0".into(), bytes: 10.0, lookup: false },
        ];
        let t = plan_tiers(&g, 5.0, 20.0, Params::default());
        assert_eq!(t, vec![Tier::Disk, Tier::Ram]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn brute(p: &Qubo) -> f64 {
        let mut best = f64::INFINITY;
        for m in 0u32..(1 << p.n) {
            let x: Vec<bool> = (0..p.n).map(|i| m >> i & 1 == 1).collect();
            best = best.min(p.eval(&x));
        }
        best
    }

    #[test]
    fn matches_brute_force_on_small_random_qubo() {
        let mut r = Rng(12345);
        let mut ok = 0;
        for _ in 0..10 {
            let n = 12;
            let mut p = Qubo::new(n);
            for i in 0..n {
                for j in i..n {
                    p.add(i, j, r.next() * 2.0 - 1.0);
                }
            }
            let (_, f) = solve(&p, Params::default());
            if (f - brute(&p)).abs() < 1e-9 {
                ok += 1;
            }
        }
        assert!(ok >= 9, "found optimum in {ok}/10");
    }

    #[test]
    fn placement_respects_capacity_and_beats_naive_prefix() {
        let size: Vec<f64> = (0..24).map(|i| 1.0 + (i % 5) as f64).collect();
        let value: Vec<f64> = (0..24).map(|i| 1.0 + ((i * 7) % 11) as f64).collect();
        let cap = 30.0;
        let x = place_layers(&size, &value, cap, 0.5, Params::default());
        let used: f64 = (0..24).filter(|&i| x[i]).map(|i| size[i]).sum();
        assert!(used <= cap);
        // naive: fill from the first layer until full
        let mut naive = vec![false; 24];
        let mut u = 0.0;
        for i in 0..24 {
            if u + size[i] <= cap {
                naive[i] = true;
                u += size[i];
            }
        }
        assert!(placement_value(&x, &value, 0.5) >= placement_value(&naive, &value, 0.5));
    }
}
