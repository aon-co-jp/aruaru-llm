//! np.linalg subset: solve, inv, det (Gaussian elimination with partial pivoting).
use crate::np::Array;

fn square(a: &Array) -> Result<usize, String> {
    if a.ndim() != 2 || a.shape()[0] != a.shape()[1] {
        return Err("matrix must be square".into());
    }
    Ok(a.shape()[0])
}

/// Solve A x = b for one right-hand side vector (or several as columns of a 2-D b).
pub fn solve(a: &Array, b: &Array) -> Result<Array, String> {
    let n = square(a)?;
    let (bm, cols) = if b.ndim() == 1 { (b.len(), 1) } else { (b.shape()[0], b.shape()[1]) };
    if bm != n {
        return Err("solve: shape mismatch".into());
    }
    let mut m = a.to_vec();
    let mut r = b.to_vec();
    for c in 0..n {
        let p = (c..n).max_by(|&i, &j| m[i * n + c].abs().partial_cmp(&m[j * n + c].abs()).unwrap()).unwrap();
        if m[p * n + c].abs() < 1e-300 {
            return Err("singular matrix".into());
        }
        if p != c {
            for k in 0..n {
                m.swap(p * n + k, c * n + k);
            }
            for k in 0..cols {
                r.swap(p * cols + k, c * cols + k);
            }
        }
        for i in c + 1..n {
            let f = m[i * n + c] / m[c * n + c];
            for k in c..n {
                m[i * n + k] -= f * m[c * n + k];
            }
            for k in 0..cols {
                r[i * cols + k] -= f * r[c * cols + k];
            }
        }
    }
    for i in (0..n).rev() {
        for k in 0..cols {
            let mut s = r[i * cols + k];
            for j in i + 1..n {
                s -= m[i * n + j] * r[j * cols + k];
            }
            r[i * cols + k] = s / m[i * n + i];
        }
    }
    Array::from_shape_vec(b.shape(), r)
}

pub fn inv(a: &Array) -> Result<Array, String> {
    let n = square(a)?;
    solve(a, &crate::np::eye(n))
}

pub fn det(a: &Array) -> Result<f64, String> {
    let n = square(a)?;
    let mut m = a.to_vec();
    let mut d = 1.0;
    for c in 0..n {
        let p = (c..n).max_by(|&i, &j| m[i * n + c].abs().partial_cmp(&m[j * n + c].abs()).unwrap()).unwrap();
        if m[p * n + c] == 0.0 {
            return Ok(0.0);
        }
        if p != c {
            for k in 0..n {
                m.swap(p * n + k, c * n + k);
            }
            d = -d;
        }
        d *= m[c * n + c];
        for i in c + 1..n {
            let f = m[i * n + c] / m[c * n + c];
            for k in c..n {
                m[i * n + k] -= f * m[c * n + k];
            }
        }
    }
    Ok(d)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn solve_inv_det() {
        let a = Array::from_rows(&[vec![2.0, 1.0], vec![1.0, 3.0]]);
        let x = solve(&a, &Array::from_vec(vec![3.0, 5.0])).unwrap();
        assert!((x.get(&[0]) - 0.8).abs() < 1e-12 && (x.get(&[1]) - 1.4).abs() < 1e-12);
        assert!((det(&a).unwrap() - 5.0).abs() < 1e-12);
        let p = a.dot(&inv(&a).unwrap()).unwrap();
        for (i, v) in p.to_vec().iter().enumerate() {
            assert!((v - if i % 3 == 0 { 1.0 } else { 0.0 }).abs() < 1e-12);
        }
    }
    #[test]
    fn singular_and_nonsquare() {
        let s = Array::from_rows(&[vec![1.0, 2.0], vec![2.0, 4.0]]);
        assert!(inv(&s).is_err());
        assert_eq!(det(&s).unwrap(), 0.0);
        assert!(det(&Array::from_vec(vec![1.0, 2.0])).is_err());
    }
}
