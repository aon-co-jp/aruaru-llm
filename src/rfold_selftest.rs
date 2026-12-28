// Bundled self test for aruaru-llm (`aruaru-llm rfold-plugin selftest`): np, bifurcation and plugin on tiny synthetic data.
// fold / model index / tier placement of the RFold crate are covered by `rfold selftest`.
#![allow(dead_code)]
use crate::{bifurcation, np, rfold_plugin as plugin};

pub fn run() -> (Vec<String>, usize) {
    let mut out = Vec::new();
    let mut bad = 0usize;
    let mut check = |name: &str, r: Result<String, String>| match r {
        Ok(d) => out.push(format!("[OK]  {name} — {d}")),
        Err(e) => {
            bad += 1;
            out.push(format!("[NG]  {name} — {e}"));
        }
    };

    check("np (RNumPy): dot / solve / inv", (|| {
        let a = np::Array::from_rows(&[vec![2.0, 1.0], vec![1.0, 3.0]]);
        let b = np::Array::from_vec(vec![3.0, 5.0]);
        let x = np::linalg::solve(&a, &b)?;
        let back = a.dot(&x)?;
        let d = back.as_slice().iter().zip(b.as_slice()).map(|(p, q)| (p - q).abs()).fold(0.0, f64::max);
        let id = a.dot(&np::linalg::inv(&a)?)?;
        let e = (id.as_slice()[0] - 1.0).abs() + id.as_slice()[1].abs();
        if d < 1e-9 && e < 1e-9 { Ok("A·x = b and A·A⁻¹ = I".into()) } else { Err(format!("residual {d}, {e}")) }
    })());

    check("bifurcation: QUBO on np::Array vs brute force (n=10)", (|| {
        let n = 10usize;
        let mut v = vec![0.0; n * n];
        let mut s = 12345u64;
        for i in 0..n {
            for j in i..n {
                s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                let r = ((s >> 33) as f64 / (1u64 << 31) as f64) * 2.0 - 1.0;
                v[i * n + j] = r;
                v[j * n + i] = r;
            }
        }
        let q = np::Array::from_shape_vec(&[n, n], v)?;
        let (_, val) = bifurcation::sample_qubo_array(&q, bifurcation::Params::default())?;
        let mut best = f64::MAX;
        for m in 0..(1u32 << n) {
            let x = np::Array::from_vec((0..n).map(|i| ((m >> i) & 1) as f64).collect());
            let f = x.dot(&q.dot(&x)?)?.as_slice()[0];
            best = best.min(f);
        }
        if (val - best).abs() < 1e-9 { Ok(format!("found the optimum {best:.4}")) } else { Err(format!("got {val}, optimum {best}")) }
    })());

    check("bifurcation: max-cut on a triangle", (|| {
        let (_, cut) = bifurcation::max_cut(3, &[(0, 1, 1.0), (1, 2, 1.0), (0, 2, 1.0)], bifurcation::Params::default());
        if (cut - 2.0).abs() < 1e-9 { Ok("cut = 2".into()) } else { Err(format!("cut = {cut}, expected 2")) }
    })());

    check("plugin: install twice → 'already installed' (EN/JA)", (|| {
        let d = std::env::temp_dir().join(format!("rfold-selftest-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let a = plugin::ensure(&d, plugin::PLUGIN_VERSION, None, plugin::Choice::IfMissing).map_err(|e| e.to_string())?;
        let b = plugin::ensure(&d, plugin::PLUGIN_VERSION, None, plugin::Choice::IfMissing).map_err(|e| e.to_string())?;
        let _ = std::fs::remove_dir_all(&d);
        if a.installed_now && !b.installed_now && b.message.contains("already") && b.message.contains("既に") { Ok("installed, then reported as already installed".into()) } else { Err(format!("{} / {}", a.message, b.message)) }
    })());

    (out, bad)
}

/// Print the results in English and Japanese; returns the process exit code.
pub fn print_and_code() -> i32 {
    let (lines, bad) = run();
    for l in &lines {
        println!("{l}");
    }
    if bad == 0 {
        println!("\nALL OK ({} checks) / すべて成功({}項目)\nThis checks that the code runs here; it does not measure speed. / 動作確認のみで、速度は測っていません。", lines.len(), lines.len());
        0
    } else {
        println!("\n{bad} FAILED / {bad} 項目が失敗しました。この表示を貼ってください。");
        1
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn selftest_passes() {
        let (l, bad) = super::run();
        assert_eq!(bad, 0, "{l:#?}");
    }
}
