//! Reads the tensor index of a model file (safetensors or GGUF) and groups tensors by layer,
//! so `sbm_place::plan_tiers` get real byte ranges instead of guesses.
//! モデルファイル(safetensors / GGUF)の索引を読み、層ごとのバイト範囲を出す。
//!
//! Only the header is read (no weights are touched). Pure std, no JSON crate. Independent
//! implementation of the published formats (safetensors: 8-byte LE header length + JSON; GGUF v2/v3).
//! Limits: GGUF tensor sizes come from the gaps between sorted offsets (no per-type size table), so
//! the last tensor ends at the file end; a layer's range is min..max of its tensors, which can cover
//! unrelated bytes if a file interleaves layers. Not tested on real multi-GB models yet.

use std::ops::Range;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tensor {
    pub name: String,
    pub range: Range<usize>, // absolute byte range in the file
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Safetensors,
    Gguf,
}

/// Detect the format from the first bytes.
pub fn detect(b: &[u8]) -> Option<Format> {
    if b.len() >= 4 && &b[..4] == b"GGUF" {
        return Some(Format::Gguf);
    }
    if b.len() >= 9 {
        let n = u64::from_le_bytes(b[..8].try_into().ok()?) as usize;
        if n > 0 && n < b.len() && b[8] == b'{' {
            return Some(Format::Safetensors);
        }
    }
    None
}

pub fn read_index(b: &[u8]) -> Result<Vec<Tensor>, String> {
    match detect(b) {
        Some(Format::Gguf) => gguf(b),
        Some(Format::Safetensors) => safetensors(b),
        None => Err("unknown model format".into()),
    }
}

// ---------------- safetensors ----------------

fn safetensors(b: &[u8]) -> Result<Vec<Tensor>, String> {
    let n = u64::from_le_bytes(b[..8].try_into().map_err(|_| "short")?) as usize;
    let end = 8usize.checked_add(n).filter(|&e| e <= b.len()).ok_or("header too long")?;
    let h = std::str::from_utf8(&b[8..end]).map_err(|_| "header not utf-8")?;
    let base = end;
    let bytes = h.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    // top-level object: "name": { ... "data_offsets":[a,b] ... }
    let mut depth = 0i32;
    while i < bytes.len() {
        match bytes[i] {
            b'{' | b'[' => depth += 1,
            b'}' | b']' => depth -= 1,
            b'"' => {
                let (s, next) = json_str(bytes, i)?;
                i = next;
                if depth == 1 && bytes.get(skip_ws(bytes, i)) == Some(&b':') {
                    // value starts after colon
                    let vstart = skip_ws(bytes, i) + 1;
                    let vend = match_value_end(bytes, skip_ws(bytes, vstart))?;
                    let val = &h[vstart..vend];
                    if s != "__metadata__" {
                        if let Some(r) = offsets(val) {
                            if r.1 < r.0 || base + r.1 > b.len() {
                                return Err(format!("tensor {s}: bad offsets"));
                            }
                            out.push(Tensor { name: s, range: base + r.0..base + r.1 });
                        }
                    }
                    i = vend;
                    continue;
                }
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    out.sort_by_key(|t| t.range.start);
    Ok(out)
}

fn skip_ws(b: &[u8], mut i: usize) -> usize {
    while i < b.len() && (b[i] as char).is_ascii_whitespace() {
        i += 1;
    }
    i
}

fn json_str(b: &[u8], start: usize) -> Result<(String, usize), String> {
    let mut i = start + 1;
    let mut s = Vec::new();
    while i < b.len() {
        match b[i] {
            b'\\' => {
                i += 1;
                if i < b.len() {
                    s.push(b[i]);
                }
            }
            b'"' => return Ok((String::from_utf8_lossy(&s).into_owned(), i + 1)),
            c => s.push(c),
        }
        i += 1;
    }
    Err("unterminated string".into())
}

/// End index (exclusive) of the JSON value starting at `i`.
fn match_value_end(b: &[u8], mut i: usize) -> Result<usize, String> {
    if i >= b.len() {
        return Err("eof".into());
    }
    if b[i] == b'"' {
        return json_str(b, i).map(|x| x.1);
    }
    if b[i] == b'{' || b[i] == b'[' {
        let mut d = 0;
        while i < b.len() {
            match b[i] {
                b'{' | b'[' => d += 1,
                b'}' | b']' => {
                    d -= 1;
                    if d == 0 {
                        return Ok(i + 1);
                    }
                }
                b'"' => {
                    i = json_str(b, i)?.1;
                    continue;
                }
                _ => {}
            }
            i += 1;
        }
        return Err("unterminated value".into());
    }
    while i < b.len() && !matches!(b[i], b',' | b'}' | b']') {
        i += 1;
    }
    Ok(i)
}

fn offsets(val: &str) -> Option<(usize, usize)> {
    let k = val.find("\"data_offsets\"")?;
    let rest = &val[k..];
    let a = rest.find('[')?;
    let z = rest[a..].find(']')? + a;
    let mut it = rest[a + 1..z].split(',').map(|x| x.trim().parse::<usize>());
    Some((it.next()?.ok()?, it.next()?.ok()?))
}

// ---------------- GGUF ----------------

struct Cur<'a> {
    b: &'a [u8],
    p: usize,
}
impl<'a> Cur<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let e = self.p.checked_add(n).filter(|&e| e <= self.b.len()).ok_or("gguf: truncated")?;
        let s = &self.b[self.p..e];
        self.p = e;
        Ok(s)
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn string(&mut self) -> Result<String, String> {
        let n = self.u64()? as usize;
        Ok(String::from_utf8_lossy(self.take(n)?).into_owned())
    }
    /// Skip one value of GGUF metadata type `t`; returns it as u64 when it is an integer.
    fn value(&mut self, t: u32) -> Result<Option<u64>, String> {
        Ok(match t {
            0 | 1 | 7 => Some(self.take(1)?[0] as u64),
            2 | 3 => Some(u16::from_le_bytes(self.take(2)?.try_into().unwrap()) as u64),
            4 | 5 => Some(self.u32()? as u64),
            6 => {
                self.take(4)?;
                None
            }
            8 => {
                self.string()?;
                None
            }
            9 => {
                let et = self.u32()?;
                let n = self.u64()?;
                for _ in 0..n {
                    self.value(et)?;
                }
                None
            }
            10 | 11 => Some(self.u64()?),
            12 => {
                self.take(8)?;
                None
            }
            _ => return Err(format!("gguf: unknown value type {t}")),
        })
    }
}

fn gguf(b: &[u8]) -> Result<Vec<Tensor>, String> {
    let mut c = Cur { b, p: 4 };
    let ver = c.u32()?;
    if !(2..=3).contains(&ver) {
        return Err(format!("gguf: unsupported version {ver}"));
    }
    let n_t = c.u64()? as usize;
    let n_kv = c.u64()? as usize;
    let mut align = 32u64;
    for _ in 0..n_kv {
        let key = c.string()?;
        let t = c.u32()?;
        let v = c.value(t)?;
        if key == "general.alignment" {
            if let Some(a) = v.filter(|&a| a > 0) {
                align = a;
            }
        }
    }
    let mut infos = Vec::with_capacity(n_t.min(1 << 20));
    for _ in 0..n_t {
        let name = c.string()?;
        let nd = c.u32()? as usize;
        for _ in 0..nd {
            c.u64()?;
        }
        c.u32()?; // type
        infos.push((name, c.u64()? as usize));
    }
    let a = align as usize;
    let data = (c.p + a - 1) / a * a;
    infos.sort_by_key(|x| x.1);
    let mut out = Vec::with_capacity(infos.len());
    for i in 0..infos.len() {
        let start = data + infos[i].1;
        let end = if i + 1 < infos.len() { data + infos[i + 1].1 } else { b.len() };
        if start > end || end > b.len() {
            return Err(format!("gguf: tensor {} out of file", infos[i].0));
        }
        out.push(Tensor { name: infos[i].0.clone(), range: start..end });
    }
    Ok(out)
}

// ---------------- layer grouping ----------------

/// Layer number from names like `blk.12.attn_q.weight` or `model.layers.12.mlp...`.
pub fn layer_of(name: &str) -> Option<usize> {
    for key in ["blk.", "layers.", "h.", "block."] {
        if let Some(p) = name.find(key) {
            let rest = &name[p + key.len()..];
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if !digits.is_empty() && rest[digits.len()..].starts_with('.') {
                return digits.parse().ok();
            }
        }
    }
    None
}

/// Token-index-addressed tables (read a few rows per token): cheap to leave in slow memory.
pub fn is_lookup(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.contains("token_embd") || n.contains("embed_tokens") || n.contains("wte") || n.contains("engram")
}

#[derive(Clone, Debug)]
pub struct Layout {
    /// One range per layer 0..=max (empty range when a layer has no tensor).
    pub layers: Vec<Range<usize>>,
    /// Tensors outside any layer (embedding, output, norms): (name, range, lookup).
    pub others: Vec<(String, Range<usize>, bool)>,
}

pub fn layout(tensors: &[Tensor]) -> Layout {
    let mut layers: Vec<Option<Range<usize>>> = Vec::new();
    let mut others = Vec::new();
    for t in tensors {
        match layer_of(&t.name) {
            Some(l) => {
                if layers.len() <= l {
                    layers.resize(l + 1, None);
                }
                layers[l] = Some(match &layers[l] {
                    Some(r) => r.start.min(t.range.start)..r.end.max(t.range.end),
                    None => t.range.clone(),
                });
            }
            None => others.push((t.name.clone(), t.range.clone(), is_lookup(&t.name))),
        }
    }
    Layout { layers: layers.into_iter().map(|r| r.unwrap_or(0..0)).collect(), others }
}

/// Build the groups `sbm::plan_tiers` expects: one per layer (dense) + each non-layer tensor.
pub fn groups(l: &Layout) -> Vec<crate::sbm_place::Group> {
    let mut g: Vec<crate::sbm_place::Group> = l
        .layers
        .iter()
        .enumerate()
        .map(|(i, r)| crate::sbm_place::Group { name: format!("layer{i}"), bytes: (r.end - r.start) as f64, lookup: false })
        .collect();
    for (n, r, lookup) in &l.others {
        g.push(crate::sbm_place::Group { name: n.clone(), bytes: (r.end - r.start) as f64, lookup: *lookup });
    }
    g
}


#[cfg(test)]
mod tests {
    use super::*;

    fn st(names: &[(&str, usize)]) -> Vec<u8> {
        let mut off = 0;
        let mut h = String::from("{\"__metadata__\":{\"format\":\"pt\"}");
        for (n, sz) in names {
            h.push_str(&format!(",\"{n}\":{{\"dtype\":\"F32\",\"shape\":[{}],\"data_offsets\":[{},{}]}}", sz / 4, off, off + sz));
            off += sz;
        }
        h.push('}');
        let mut v = (h.len() as u64).to_le_bytes().to_vec();
        v.extend(h.as_bytes());
        v.extend(vec![7u8; off]);
        v
    }

    #[test]
    fn safetensors_layers_and_lookup() {
        let f = st(&[("model.embed_tokens.weight", 400), ("model.layers.0.q.weight", 40), ("model.layers.1.q.weight", 40), ("lm_head.weight", 8)]);
        assert_eq!(detect(&f), Some(Format::Safetensors));
        let t = read_index(&f).unwrap();
        assert_eq!(t.len(), 4);
        let l = layout(&t);
        assert_eq!(l.layers.len(), 2);
        assert_eq!(l.layers[0].end - l.layers[0].start, 40);
        assert!(l.others.iter().any(|(n, _, lk)| n.contains("embed_tokens") && *lk));
        assert!(l.others.iter().any(|(n, _, lk)| n == "lm_head.weight" && !*lk));
    }

    fn gstr(v: &mut Vec<u8>, s: &str) {
        v.extend((s.len() as u64).to_le_bytes());
        v.extend(s.as_bytes());
    }

    #[test]
    fn gguf_offsets_and_alignment() {
        let mut v = b"GGUF".to_vec();
        v.extend(3u32.to_le_bytes());
        v.extend(3u64.to_le_bytes()); // tensors
        v.extend(2u64.to_le_bytes()); // kv
        gstr(&mut v, "general.alignment");
        v.extend(4u32.to_le_bytes());
        v.extend(64u32.to_le_bytes());
        gstr(&mut v, "general.name");
        v.extend(8u32.to_le_bytes());
        gstr(&mut v, "x");
        for (n, off) in [("token_embd.weight", 0u64), ("blk.0.attn_q.weight", 128), ("blk.1.attn_q.weight", 192)] {
            gstr(&mut v, n);
            v.extend(1u32.to_le_bytes());
            v.extend(32u64.to_le_bytes());
            v.extend(0u32.to_le_bytes());
            v.extend(off.to_le_bytes());
        }
        while v.len() % 64 != 0 {
            v.push(0);
        }
        let data = v.len();
        v.extend(vec![1u8; 256]);
        let t = read_index(&v).unwrap();
        assert_eq!(t[0].range, data..data + 128);
        assert_eq!(t[2].range, data + 192..data + 256);
        let l = layout(&t);
        assert_eq!(l.layers.len(), 2);
        assert!(l.others[0].2);
        let g = groups(&l);
        assert_eq!(g.len(), 3);
        assert!(g[2].lookup);
    }

    #[test]
    fn rejects_garbage() {
        assert!(read_index(b"nonsense!!").is_err());
        let mut v = b"GGUF".to_vec();
        v.extend(3u32.to_le_bytes());
        assert!(read_index(&v).is_err());
    }
}
