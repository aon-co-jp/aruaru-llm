use std::ops::{Add, Div, Mul, Sub};
use std::thread;

#[derive(Clone, Debug, PartialEq)]
pub struct Array {
    shape: Vec<usize>,
    data: Vec<f64>,
}

fn size(shape: &[usize]) -> usize {
    shape.iter().product()
}

pub fn zeros(shape: &[usize]) -> Array {
    full(shape, 0.0)
}
pub fn ones(shape: &[usize]) -> Array {
    full(shape, 1.0)
}
pub fn full(shape: &[usize], v: f64) -> Array {
    Array { shape: shape.to_vec(), data: vec![v; size(shape)] }
}
pub fn eye(n: usize) -> Array {
    let mut a = zeros(&[n, n]);
    for i in 0..n {
        a.data[i * n + i] = 1.0;
    }
    a
}
/// np.arange(start, stop, step)
pub fn arange(start: f64, stop: f64, step: f64) -> Array {
    assert!(step != 0.0);
    let n = ((stop - start) / step).ceil().max(0.0) as usize;
    Array::from_vec((0..n).map(|i| start + step * i as f64).collect())
}
/// np.linspace(start, stop, num) (endpoint included)
pub fn linspace(start: f64, stop: f64, num: usize) -> Array {
    if num == 1 {
        return Array::from_vec(vec![start]);
    }
    let d = (stop - start) / (num.max(2) - 1) as f64;
    Array::from_vec((0..num).map(|i| if i + 1 == num { stop } else { start + d * i as f64 }).collect())
}

impl Array {
    pub fn from_vec(v: Vec<f64>) -> Array {
        Array { shape: vec![v.len()], data: v }
    }
    pub fn from_shape_vec(shape: &[usize], v: Vec<f64>) -> Result<Array, String> {
        if size(shape) != v.len() {
            return Err(format!("cannot make shape {shape:?} from {} values", v.len()));
        }
        Ok(Array { shape: shape.to_vec(), data: v })
    }
    pub fn from_rows(rows: &[Vec<f64>]) -> Array {
        let c = rows.first().map_or(0, |r| r.len());
        let mut d = Vec::with_capacity(rows.len() * c);
        for r in rows {
            assert_eq!(r.len(), c, "ragged rows");
            d.extend_from_slice(r);
        }
        Array { shape: vec![rows.len(), c], data: d }
    }
    pub fn shape(&self) -> &[usize] {
        &self.shape
    }
    pub fn ndim(&self) -> usize {
        self.shape.len()
    }
    pub fn len(&self) -> usize {
        self.data.len()
    }
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }
    pub fn as_slice(&self) -> &[f64] {
        &self.data
    }
    pub fn to_vec(&self) -> Vec<f64> {
        self.data.clone()
    }
    pub fn get(&self, idx: &[usize]) -> f64 {
        assert_eq!(idx.len(), self.shape.len());
        let mut f = 0;
        for (i, (&ix, &s)) in idx.iter().zip(&self.shape).enumerate() {
            assert!(ix < s, "index {ix} out of range for axis {i} with size {s}");
            f = f * s + ix;
        }
        self.data[f]
    }
    pub fn set(&mut self, idx: &[usize], v: f64) {
        let mut f = 0;
        for (&ix, &s) in idx.iter().zip(&self.shape) {
            assert!(ix < s);
            f = f * s + ix;
        }
        self.data[f] = v;
    }
    /// np.reshape; one dimension may be usize::MAX meaning "infer" (-1).
    pub fn reshape(&self, shape: &[usize]) -> Result<Array, String> {
        let mut s = shape.to_vec();
        if let Some(p) = s.iter().position(|&x| x == usize::MAX) {
            let rest: usize = s.iter().filter(|&&x| x != usize::MAX).product();
            if rest == 0 || self.data.len() % rest != 0 {
                return Err("cannot infer dimension".into());
            }
            s[p] = self.data.len() / rest;
        }
        Array::from_shape_vec(&s, self.data.clone())
    }
    pub fn flatten(&self) -> Array {
        Array::from_vec(self.data.clone())
    }
    /// 2-D transpose (1-D is returned unchanged, like NumPy).
    pub fn t(&self) -> Array {
        if self.ndim() != 2 {
            assert!(self.ndim() < 2, "t() supports 1-D and 2-D only");
            return self.clone();
        }
        let (r, c) = (self.shape[0], self.shape[1]);
        let mut d = vec![0.0; r * c];
        for i in 0..r {
            for j in 0..c {
                d[j * r + i] = self.data[i * c + j];
            }
        }
        Array { shape: vec![c, r], data: d }
    }
    /// Row `i` of a 2-D array (copy).
    pub fn row(&self, i: usize) -> Array {
        assert_eq!(self.ndim(), 2);
        let c = self.shape[1];
        Array::from_vec(self.data[i * c..(i + 1) * c].to_vec())
    }
    pub fn col(&self, j: usize) -> Array {
        assert_eq!(self.ndim(), 2);
        let (r, c) = (self.shape[0], self.shape[1]);
        Array::from_vec((0..r).map(|i| self.data[i * c + j]).collect())
    }

    // ---- element-wise ----
    pub fn mapv(&self, f: impl Fn(f64) -> f64) -> Array {
        Array { shape: self.shape.clone(), data: self.data.iter().map(|&x| f(x)).collect() }
    }
    pub fn abs(&self) -> Array {
        self.mapv(f64::abs)
    }
    pub fn sqrt(&self) -> Array {
        self.mapv(f64::sqrt)
    }
    pub fn exp(&self) -> Array {
        self.mapv(f64::exp)
    }
    pub fn ln(&self) -> Array {
        self.mapv(f64::ln)
    }
    pub fn tanh(&self) -> Array {
        self.mapv(f64::tanh)
    }
    /// np.sign: -1, 0 or +1 (0 stays 0, unlike the bifurcation helper).
    pub fn sign(&self) -> Array {
        self.mapv(|x| if x > 0.0 { 1.0 } else if x < 0.0 { -1.0 } else { 0.0 })
    }
    pub fn clip(&self, lo: f64, hi: f64) -> Array {
        self.mapv(|x| x.max(lo).min(hi))
    }
    pub fn powi(&self, n: i32) -> Array {
        self.mapv(|x| x.powi(n))
    }

    /// Broadcasting binary operation (NumPy rules: align shapes on the right, size-1 axes stretch).
    pub fn zip_with(&self, o: &Array, f: impl Fn(f64, f64) -> f64) -> Result<Array, String> {
        if self.shape == o.shape {
            return Ok(Array { shape: self.shape.clone(), data: self.data.iter().zip(&o.data).map(|(&a, &b)| f(a, b)).collect() });
        }
        let nd = self.ndim().max(o.ndim());
        let pad = |s: &[usize]| {
            let mut v = vec![1; nd - s.len()];
            v.extend_from_slice(s);
            v
        };
        let (sa, sb) = (pad(&self.shape), pad(&o.shape));
        let mut out = Vec::with_capacity(nd);
        for i in 0..nd {
            if sa[i] == sb[i] || sb[i] == 1 {
                out.push(sa[i]);
            } else if sa[i] == 1 {
                out.push(sb[i]);
            } else {
                return Err(format!("shapes {:?} and {:?} cannot be broadcast", self.shape, o.shape));
            }
        }
        let strides = |s: &[usize]| {
            let mut st = vec![0usize; nd];
            let mut acc = 1;
            for i in (0..nd).rev() {
                st[i] = if s[i] == 1 { 0 } else { acc };
                acc *= s[i];
            }
            st
        };
        let (ta, tb) = (strides(&sa), strides(&sb));
        let n = size(&out);
        let mut data = Vec::with_capacity(n);
        let mut idx = vec![0usize; nd];
        for _ in 0..n {
            let (mut ia, mut ib) = (0, 0);
            for d in 0..nd {
                ia += idx[d] * ta[d];
                ib += idx[d] * tb[d];
            }
            data.push(f(self.data[ia], o.data[ib]));
            for d in (0..nd).rev() {
                idx[d] += 1;
                if idx[d] < out[d] {
                    break;
                }
                idx[d] = 0;
            }
        }
        Ok(Array { shape: out, data })
    }

    // ---- reductions ----
    pub fn sum(&self) -> f64 {
        self.data.iter().sum()
    }
    pub fn mean(&self) -> f64 {
        self.sum() / self.data.len() as f64
    }
    /// Population standard deviation (np.std default, ddof = 0).
    pub fn std(&self) -> f64 {
        let m = self.mean();
        (self.data.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / self.data.len() as f64).sqrt()
    }
    pub fn max(&self) -> f64 {
        self.data.iter().cloned().fold(f64::NEG_INFINITY, f64::max)
    }
    pub fn min(&self) -> f64 {
        self.data.iter().cloned().fold(f64::INFINITY, f64::min)
    }
    pub fn argmax(&self) -> usize {
        let mut b = 0;
        for i in 1..self.data.len() {
            if self.data[i] > self.data[b] {
                b = i;
            }
        }
        b
    }
    pub fn argmin(&self) -> usize {
        let mut b = 0;
        for i in 1..self.data.len() {
            if self.data[i] < self.data[b] {
                b = i;
            }
        }
        b
    }
    fn reduce_axis(&self, axis: usize, f: impl Fn(&mut dyn Iterator<Item = f64>, usize) -> f64) -> Array {
        assert!(axis < self.ndim(), "axis out of range");
        let outer: usize = self.shape[..axis].iter().product();
        let len = self.shape[axis];
        let inner: usize = self.shape[axis + 1..].iter().product();
        let mut out = Vec::with_capacity(outer * inner);
        for o in 0..outer {
            for i in 0..inner {
                let mut it = (0..len).map(|k| self.data[(o * len + k) * inner + i]);
                out.push(f(&mut it, len));
            }
        }
        let mut shape = self.shape.clone();
        shape.remove(axis);
        if shape.is_empty() {
            shape.push(1);
        }
        Array { shape, data: out }
    }
    pub fn sum_axis(&self, axis: usize) -> Array {
        self.reduce_axis(axis, |it, _| it.sum())
    }
    pub fn mean_axis(&self, axis: usize) -> Array {
        self.reduce_axis(axis, |it, n| it.sum::<f64>() / n as f64)
    }
    pub fn max_axis(&self, axis: usize) -> Array {
        self.reduce_axis(axis, |it, _| it.fold(f64::NEG_INFINITY, f64::max))
    }

    // ---- products ----
    /// np.dot / np.matmul for 1-D·1-D (scalar as 1-element array), 2-D·1-D, 1-D·2-D and 2-D·2-D.
    pub fn dot(&self, o: &Array) -> Result<Array, String> {
        match (self.ndim(), o.ndim()) {
            (1, 1) => {
                if self.len() != o.len() {
                    return Err("dot: length mismatch".into());
                }
                Ok(Array::from_vec(vec![self.data.iter().zip(&o.data).map(|(a, b)| a * b).sum()]))
            }
            (2, 1) => self.dot(&o.reshape(&[o.len(), 1])?).and_then(|r| r.reshape(&[r.shape[0]])),
            (1, 2) => self.reshape(&[1, self.len()])?.dot(o).and_then(|r| r.reshape(&[r.shape[1]])),
            (2, 2) => {
                let (m, k, n) = (self.shape[0], self.shape[1], o.shape[1]);
                if k != o.shape[0] {
                    return Err(format!("matmul: {:?} x {:?}", self.shape, o.shape));
                }
                let mut out = vec![0.0; m * n];
                let work = m * n * k;
                let threads = if work > 1_000_000 { thread::available_parallelism().map(|x| x.get()).unwrap_or(1).min(m) } else { 1 };
                let (a, b) = (&self.data, &o.data);
                let kernel = |rows: std::ops::Range<usize>, dst: &mut [f64]| {
                    for (ri, i) in rows.enumerate() {
                        let drow = &mut dst[ri * n..(ri + 1) * n];
                        for p in 0..k {
                            let av = a[i * k + p];
                            let brow = &b[p * n..(p + 1) * n];
                            for j in 0..n {
                                drow[j] += av * brow[j];
                            }
                        }
                    }
                };
                if threads <= 1 {
                    kernel(0..m, &mut out);
                } else {
                    let per = (m + threads - 1) / threads;
                    thread::scope(|s| {
                        for (ci, chunk) in out.chunks_mut(per * n).enumerate() {
                            let kernel = &kernel;
                            s.spawn(move || kernel(ci * per..ci * per + chunk.len() / n, chunk));
                        }
                    });
                }
                Ok(Array { shape: vec![m, n], data: out })
            }
            _ => Err("dot: only 1-D and 2-D supported".into()),
        }
    }
}

macro_rules! binop {
    ($tr:ident, $m:ident, $op:tt) => {
        impl $tr<&Array> for &Array {
            type Output = Array;
            fn $m(self, o: &Array) -> Array {
                self.zip_with(o, |a, b| a $op b).expect("broadcast")
            }
        }
        impl $tr<f64> for &Array {
            type Output = Array;
            fn $m(self, o: f64) -> Array {
                self.mapv(|a| a $op o)
            }
        }
    };
}
binop!(Add, add, +);
binop!(Sub, sub, -);
binop!(Mul, mul, *);
binop!(Div, div, /);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructors() {
        assert_eq!(arange(0.0, 5.0, 2.0).to_vec(), vec![0.0, 2.0, 4.0]);
        assert_eq!(linspace(0.0, 1.0, 5).to_vec(), vec![0.0, 0.25, 0.5, 0.75, 1.0]);
        assert_eq!(eye(2).to_vec(), vec![1.0, 0.0, 0.0, 1.0]);
        assert_eq!(zeros(&[2, 3]).len(), 6);
    }

    #[test]
    fn reshape_transpose_index() {
        let a = arange(0.0, 6.0, 1.0).reshape(&[2, 3]).unwrap();
        assert_eq!(a.get(&[1, 2]), 5.0);
        assert_eq!(a.t().shape(), &[3, 2]);
        assert_eq!(a.t().get(&[2, 1]), 5.0);
        assert_eq!(a.reshape(&[usize::MAX, 2]).unwrap().shape(), &[3, 2]);
        assert!(a.reshape(&[4, 2]).is_err());
        assert_eq!(a.row(1).to_vec(), vec![3.0, 4.0, 5.0]);
        assert_eq!(a.col(0).to_vec(), vec![0.0, 3.0]);
    }

    #[test]
    fn broadcasting_matches_numpy_rules() {
        let a = Array::from_rows(&[vec![1.0, 2.0, 3.0], vec![4.0, 5.0, 6.0]]);
        let row = Array::from_vec(vec![10.0, 20.0, 30.0]);
        assert_eq!((&a + &row).to_vec(), vec![11.0, 22.0, 33.0, 14.0, 25.0, 36.0]);
        let colv = Array::from_shape_vec(&[2, 1], vec![100.0, 200.0]).unwrap();
        assert_eq!((&a + &colv).to_vec(), vec![101.0, 102.0, 103.0, 204.0, 205.0, 206.0]);
        assert_eq!((&a * 2.0).get(&[1, 1]), 10.0);
        assert!(a.zip_with(&Array::from_vec(vec![1.0, 2.0]), |x, y| x + y).is_err());
        // outer-product style: (3,1) * (1,3)
        let c = Array::from_shape_vec(&[3, 1], vec![1.0, 2.0, 3.0]).unwrap();
        let r = Array::from_shape_vec(&[1, 3], vec![1.0, 10.0, 100.0]).unwrap();
        let o = &c * &r;
        assert_eq!(o.shape(), &[3, 3]);
        assert_eq!(o.get(&[2, 2]), 300.0);
    }

    #[test]
    fn reductions() {
        let a = Array::from_rows(&[vec![1.0, 2.0, 3.0], vec![4.0, 5.0, 6.0]]);
        assert_eq!(a.sum(), 21.0);
        assert_eq!(a.sum_axis(0).to_vec(), vec![5.0, 7.0, 9.0]);
        assert_eq!(a.sum_axis(1).to_vec(), vec![6.0, 15.0]);
        assert_eq!(a.mean_axis(1).to_vec(), vec![2.0, 5.0]);
        assert_eq!(a.max_axis(0).to_vec(), vec![4.0, 5.0, 6.0]);
        assert_eq!(a.argmax(), 5);
        assert_eq!(a.argmin(), 0);
        let s = Array::from_vec(vec![2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0]);
        assert!((s.std() - 2.0).abs() < 1e-12); // the classic example, population std
    }

    #[test]
    fn dot_and_matmul() {
        let a = Array::from_rows(&[vec![1.0, 2.0], vec![3.0, 4.0]]);
        let b = Array::from_rows(&[vec![5.0, 6.0], vec![7.0, 8.0]]);
        assert_eq!(a.dot(&b).unwrap().to_vec(), vec![19.0, 22.0, 43.0, 50.0]);
        assert_eq!(a.dot(&Array::from_vec(vec![1.0, 1.0])).unwrap().to_vec(), vec![3.0, 7.0]);
        assert_eq!(Array::from_vec(vec![1.0, 1.0]).dot(&a).unwrap().to_vec(), vec![4.0, 6.0]);
        assert_eq!(Array::from_vec(vec![1.0, 2.0]).dot(&Array::from_vec(vec![3.0, 4.0])).unwrap().to_vec(), vec![11.0]);
        assert!(a.dot(&Array::from_vec(vec![1.0])).is_err());
    }

    #[test]
    fn threaded_matmul_equals_single_thread_result() {
        let n = 130; // 130^3 > 1e6 -> threaded path
        let a = Array::from_shape_vec(&[n, n], (0..n * n).map(|i| (i % 7) as f64 - 3.0).collect()).unwrap();
        let b = Array::from_shape_vec(&[n, n], (0..n * n).map(|i| (i % 5) as f64 - 2.0).collect()).unwrap();
        let c = a.dot(&b).unwrap();
        // reference: naive triple loop
        let (mut ok, mut idx) = (true, 0);
        for i in [0usize, 17, 64, 129] {
            for j in [0usize, 5, 100, 129] {
                let r: f64 = (0..n).map(|p| a.get(&[i, p]) * b.get(&[p, j])).sum();
                ok &= (c.get(&[i, j]) - r).abs() < 1e-9;
                idx += 1;
            }
        }
        assert!(ok && idx == 16);
    }

    #[test]
    fn elementwise_functions() {
        let a = Array::from_vec(vec![-2.0, 0.0, 3.0]);
        assert_eq!(a.sign().to_vec(), vec![-1.0, 0.0, 1.0]);
        assert_eq!(a.clip(-1.0, 1.0).to_vec(), vec![-1.0, 0.0, 1.0]);
        assert_eq!(a.abs().to_vec(), vec![2.0, 0.0, 3.0]);
        assert_eq!(a.powi(2).to_vec(), vec![4.0, 0.0, 9.0]);
    }
}
