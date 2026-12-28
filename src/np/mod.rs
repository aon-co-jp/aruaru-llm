#![allow(dead_code)]
//! RNumPy (bundled in RFold as `rfold::np`; the standalone crate `rnumpy` has the same code): a small, dependency-free Rust subset of NumPy (f64 only), meant as the target of pl2pl's
//! `numpy.*` call mapping so that Rust and RMojo code can use the same names.
//! NumPy の主要部分だけを依存なしの Rust で。pl2pl の numpy 呼び出し変換先として使う。
//!
//! Honest limits: f64 only (no dtypes/complex), C-order contiguous arrays only, no views (slices copy),
//! `random` is a seeded xorshift generator and does NOT reproduce NumPy's random streams, no FFT.
//! Everything here is covered by unit tests but not benchmarked against NumPy/BLAS.

mod array;
pub mod linalg;
pub mod random;

pub use array::{arange, eye, full, linspace, ones, zeros, Array};
