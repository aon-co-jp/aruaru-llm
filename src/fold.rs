//! "Folding" a big model onto few GPUs: three published ideas as pure size/placement arithmetic.
//! 少ないGPUへ巨大モデルを「折りたたむ」3つの公開手法の見積もりと配置(純計算、依存なし)。
//!
//! 1. MLA (DeepSeek-V2/V3 Multi-head Latent Attention): the KV cache stores one small latent vector
//!    (+ a rope part) per token and layer instead of full K and V for every head (`kv_bytes_*`).
//! 2. MoE expert offload (llama.cpp `-ncmoe`, DeepSeek-on-one-GPU projects): attention, dense layers
//!    and the hottest experts sit in VRAM, the other experts in host RAM (`plan_experts`; the choice
//!    is made with the simulated-bifurcation solver in `sbm.rs`).
//! 3. Low-bit quantisation: weight bytes = parameters x bits / 8 (`weight_bytes`).
//! All numbers are arithmetic on the sizes you pass in; nothing here is measured speed or quality.
//! 速度・精度は未測定。入力した大きさからの計算だけ。

use crate::sbm_place::{place_layers, Params};

/// Bytes of the KV cache of a standard multi-head/GQA model.
pub fn kv_bytes_standard(layers: u64, kv_heads: u64, head_dim: u64, ctx: u64, bytes_per_elem: f64) -> f64 {
    (layers * 2 * kv_heads * head_dim * ctx) as f64 * bytes_per_elem
}

/// Bytes of the KV cache with MLA: per token and layer only `kv_lora_rank + rope_dim` numbers.
pub fn kv_bytes_mla(layers: u64, kv_lora_rank: u64, rope_dim: u64, ctx: u64, bytes_per_elem: f64) -> f64 {
    (layers * (kv_lora_rank + rope_dim) * ctx) as f64 * bytes_per_elem
}

/// Weight bytes at `bits` per parameter (8 = FP8, 4 / 2 = low-bit quantisation).
pub fn weight_bytes(params: f64, bits: f64) -> f64 {
    params * bits / 8.0
}

/// Where one expert lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Gpu,
    HostRam,
    Disk,
}

/// Decide each expert's place. `hotness[i]` = how often expert i is picked (any positive scale,
/// e.g. router hit counts); `bytes[i]` = its size. VRAM budget must already exclude attention,
/// dense layers and the KV cache. Hot experts that fit go to VRAM, then RAM, the rest to disk.
pub fn plan_experts(bytes: &[f64], hotness: &[f64], vram_budget: f64, ram_budget: f64) -> Vec<Place> {
    assert_eq!(bytes.len(), hotness.len());
    let on_gpu = place_layers(bytes, hotness, vram_budget, 0.0, Params::default());
    let mut order: Vec<usize> = (0..bytes.len()).filter(|&i| !on_gpu[i]).collect();
    order.sort_by(|&a, &b| hotness[b].partial_cmp(&hotness[a]).unwrap_or(std::cmp::Ordering::Equal));
    let mut ram = ram_budget;
    let mut out = vec![Place::Disk; bytes.len()];
    for i in 0..bytes.len() {
        if on_gpu[i] {
            out[i] = Place::Gpu;
        }
    }
    for i in order {
        if bytes[i] <= ram {
            ram -= bytes[i];
            out[i] = Place::HostRam;
        }
    }
    out
}

/// Share of the expected expert reads that hit VRAM (hotness-weighted); 1.0 = all reads on the GPU.
pub fn gpu_hit_share(hotness: &[f64], place: &[Place]) -> f64 {
    let total: f64 = hotness.iter().sum();
    if total <= 0.0 {
        return 0.0;
    }
    hotness.iter().zip(place).filter(|(_, p)| **p == Place::Gpu).map(|(h, _)| h).sum::<f64>() / total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mla_cache_is_much_smaller_than_standard() {
        // published DeepSeek-V3 shape: 61 layers, 128 heads x 128 dim (K and V), latent 512 + rope 64.
        let std_b = kv_bytes_standard(61, 128, 128, 4096, 2.0);
        let mla_b = kv_bytes_mla(61, 512, 64, 4096, 2.0);
        assert!(std_b / mla_b > 50.0, "ratio {}", std_b / mla_b);
    }

    #[test]
    fn low_bit_shrinks_weights() {
        assert_eq!(weight_bytes(8.0e9, 4.0), 4.0e9);
        assert_eq!(weight_bytes(8.0e9, 16.0) / weight_bytes(8.0e9, 2.0), 8.0);
    }

    #[test]
    fn hot_experts_take_the_gpu_and_cold_ones_leave() {
        let bytes = vec![10.0; 8];
        let hot = vec![100.0, 90.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.5];
        let p = plan_experts(&bytes, &hot, 20.0, 40.0);
        assert_eq!(p[0], Place::Gpu);
        assert_eq!(p[1], Place::Gpu);
        assert_eq!(p.iter().filter(|x| **x == Place::Gpu).count(), 2);
        assert_eq!(p.iter().filter(|x| **x == Place::HostRam).count(), 4);
        assert_eq!(p[7], Place::Disk);
        assert!(gpu_hit_share(&hot, &p) > 0.9);
    }
}
