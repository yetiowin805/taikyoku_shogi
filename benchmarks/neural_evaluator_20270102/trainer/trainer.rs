//! Trainer for the small residual networks. Deterministic for a given thread count.
//! mt DIR LABEL OUT key=value...  Files in DIR: off.u64 pcs.u32 state.u8 head.f32 (stm_white, late per board).
//! LABEL holds one f32 per board from the mover's view, NaN where the board is not trained on.
use std::{collections::HashMap, fs, time::Instant};
const C: usize = 64; // floats per row: up to 62 hidden, then the two linear phases
const NK: usize = 700;
fn read<T: Copy>(p: &str) -> Vec<T> {
    let b = fs::read(p).unwrap_or_else(|e| panic!("{p}: {e}"));
    let n = b.len() / std::mem::size_of::<T>();
    let mut v = Vec::<T>::with_capacity(n);
    unsafe { std::ptr::copy_nonoverlapping(b.as_ptr(), v.as_mut_ptr() as *mut u8, n * std::mem::size_of::<T>()); v.set_len(n); }
    v
}
fn write<T: Copy>(p: &str, v: &[T]) { fs::write(p, unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, std::mem::size_of_val(v)) }).unwrap() }
#[derive(Clone, Copy)]
struct Ptr(*mut f32);
unsafe impl Send for Ptr {}
unsafe impl Sync for Ptr {}
impl Ptr { #[allow(clippy::mut_from_ref)] unsafe fn row(&self, i: usize) -> &mut [f32; C] { &mut *(self.0.add(i * C) as *mut [f32; C]) } }
struct Tab { kind: char, at: usize, lr: f32 }
fn table_rows(k: char) -> usize { NK * 2 * match k { 'k' => 1, 'r' => 144, 's' => 16, 'q' => 1296, 'R' => 36 * 16, _ => panic!() } }
#[inline] fn region(s: usize) -> usize { (s / 36) / 3 * 12 + (s % 36) / 3 }
#[inline] fn coarse(s: usize) -> usize { (s / 36) / 6 * 6 + (s % 36) / 6 }
struct Data { off: Vec<u64>, pcs: Vec<u32>, state: Vec<u8>, head: Vec<f32> }
impl Data {
    fn n(&self) -> usize { self.off.len() - 1 }
    /// Row ids of every piece of board b as seen by view v (0 mover, 1 opponent), in all tables.
    #[inline] fn ids(&self, b: usize, v: usize, tabs: &[Tab], mut f: impl FnMut(usize)) {
        let per = (self.head[b * 2] as usize) ^ v;
        for i in self.off[b] as usize..self.off[b + 1] as usize {
            let w = self.pcs[i] as usize; let sq = w & 2047; let s = if per == 1 { 1295 - sq } else { sq };
            let k = (w >> 12) * 2 + (((w >> 11) & 1) ^ per);
            for t in tabs { f(t.at + match t.kind { 'k' => k, 'r' => k * 144 + region(s), 's' => k * 16 + self.state[i] as usize, 'q' => k * 1296 + s, _ => (k * 36 + coarse(s)) * 16 + self.state[i] as usize }); }
        }
    }
}
fn rng(s: &mut u64) -> f32 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; (*s >> 40) as f32 / (1u64 << 24) as f32 }
struct Small { w: usize, h: usize, p: Vec<f32> } // bias[w] h[h][2w+1] hb[h] o[h] ob tempo[2]
impl Small {
    fn len(w: usize, h: usize) -> usize { w + h * (2 * w + 1) + h + h + 1 + 2 }
}
struct Fwd { acc: [[f32; C]; 2], x: Vec<f32>, z: Vec<f32>, y: f32 }
fn forward(d: &Data, b: usize, tabs: &[Tab], t: Ptr, s: &Small, drop: Option<&mut u64>) -> Fwd {
    let (w, h) = (s.w, s.h); let late = d.head[b * 2 + 1];
    let mut acc = [[0f32; C]; 2];
    let _ = drop;
    for v in 0..if w > 0 { 2 } else { 1 } { let a = &mut acc[v]; d.ids(b, v, tabs, |r| { let q = unsafe { t.row(r) }; for j in 0..C { a[j] += q[j]; } }); }
    let hp = &s.p[w..]; let (hw, rest) = hp.split_at(h * (2 * w + 1)); let (hb, rest) = rest.split_at(h); let (o, rest) = rest.split_at(h);
    let mut y = rest[1] * (1. - late) + rest[2] * late + acc[0][C - 2] * (1. - late) + acc[0][C - 1] * late;
    let mut x = vec![0f32; 2 * w + 1]; let mut z = vec![0f32; h];
    if w > 0 {
        for v in 0..2 { for j in 0..w { x[v * w + j] = acc[v][j] + s.p[j]; } }
        x[2 * w] = late; y += rest[0];
        for i in 0..h { let r = &hw[i * (2 * w + 1)..(i + 1) * (2 * w + 1)]; let mut u = hb[i] + late * r[2 * w]; for j in 0..2 * w { u += x[j].clamp(0., 1.) * r[j]; } z[i] = u; y += u.clamp(0., 1.) * o[i]; }
    }
    Fwd { acc, x, z, y }
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let kv: HashMap<&str, &str> = a[4..].iter().map(|s| s.split_once('=').unwrap()).collect();
    let num = |k: &str, d: f32| kv.get(k).map_or(d, |v| v.parse().unwrap());
    let d = Data { off: read(&format!("{}/off.u64", a[1])), pcs: read(&format!("{}/pcs.u32", a[1])), state: read(&format!("{}/state.u8", a[1])), head: read(&format!("{}/head.f32", a[1])) };
    let label: Vec<f32> = read(&a[2]); assert_eq!(label.len(), d.n());
    let weight: Option<Vec<f32>> = kv.get("weight").map(|p| read(p));
    let (w, h, bs, ep, lr, wd, th) = (num("w", 32.) as usize, num("h", 16.) as usize, num("bs", 512.) as usize, num("ep", 8.) as usize, num("lr", 2e-3), num("wd", 0.), num("th", 4.) as usize);
    let h = if w == 0 { 0 } else { h }; assert!(w <= C - 2);
    let lin = num("lin", 1.) > 0.; let delta = num("huber", 2.);
    let mut tabs = vec![]; let mut rows = 0;
    for k in kv.get("tabs").unwrap_or(&"kr").chars() { tabs.push(Tab { kind: k, at: rows, lr: num(&format!("lr_{k}"), 1.) }); rows += table_rows(k); }
    let mut t = vec![0f32; rows * C]; let (mut m, mut v, mut g) = (vec![0f32; rows * C], vec![0f32; rows * C], vec![0f32; rows * C]);
    let mut seed = 88172645463325252u64 ^ ((num("seed", 1.) as u64) << 20);
    for r in 0..table_rows('k') { for j in 0..w { t[r * C + j] = (rng(&mut seed) - 0.5) * 0.1; } }
    let mut s = Small { w, h, p: vec![0f32; Small::len(w, h)] };
    for j in 0..w { s.p[j] = 0.5; }
    for i in 0..h * (2 * w + 1) { s.p[w + i] = (rng(&mut seed) - 0.5) * 2. / (2. * w as f32).sqrt(); }
    for i in 0..h { s.p[w + h * (2 * w + 1) + i] = 0.3; s.p[w + h * (2 * w + 1) + h + i] = (rng(&mut seed) - 0.5) * 0.2; }
    if let Some(p) = kv.get("init") { t = read(&format!("{p}.tab")); s.p = read(&format!("{p}.net")); assert_eq!(t.len(), rows * C); }
    let (mut sm, mut sv) = (vec![0f32; s.p.len()], vec![0f32; s.p.len()]);
    let mut train: Vec<usize> = (0..d.n()).filter(|&i| label[i].is_finite()).collect();
    let steps = ep * (train.len() / bs); let mut k = 0usize; let clock = Instant::now();
    for e in 0..ep {
        for i in (1..train.len()).rev() { let j = (rng(&mut seed) as f64 * (i + 1) as f64) as usize; train.swap(i, j.min(i)); }
        let mut tot = 0f64;
        for idx in train.chunks_exact(bs) {
            let rate = lr * 0.5 * (1. + (std::f32::consts::PI * k as f32 / steps as f32).cos()) * ((k + 1) as f32 / 200.).min(1.); k += 1;
            let (b1, b2) = (1. - 0.9f32.powi(k.min(2000) as i32), 1. - 0.999f32.powi(k.min(20000) as i32));
            let tp = Ptr(t.as_mut_ptr()); let (mp, vp, gp) = (Ptr(m.as_mut_ptr()), Ptr(v.as_mut_ptr()), Ptr(g.as_mut_ptr()));
            // Forward and the gradient with respect to both accumulators.
            let per = bs.div_ceil(th);
            let parts: Vec<(Vec<[[f32; C]; 2]>, Vec<f32>, f64)> = std::thread::scope(|sc| {
                let hs: Vec<_> = idx.chunks(per).map(|ix| { let (s, d, tabs, label, weight) = (&s, &d, &tabs, &label, &weight); sc.spawn(move || {
                    let mut ds = Vec::with_capacity(ix.len()); let mut gs = vec![0f32; s.p.len()]; let mut loss = 0f64;
                    for &b in ix {
                        let f = forward(d, b, tabs, tp, s, None); let late = d.head[b * 2 + 1]; let wt = weight.as_ref().map_or(1., |x| x[b]);
                        let r = f.y - label[b]; loss += f64::from(wt * if r.abs() < delta { 0.5 * r * r } else { delta * (r.abs() - 0.5 * delta) });
                        let gy = wt * r.clamp(-delta, delta) / bs as f32;
                        let mut da = [[0f32; C]; 2]; if lin { da[0][C - 2] = gy * (1. - late); da[0][C - 1] = gy * late; }
                        let at = s.w + s.h * (2 * s.w + 1); let n = 2 * s.w + 1; let end = gs.len();
                        gs[end - 2] += gy * (1. - late); gs[end - 1] += gy * late;
                        if s.w > 0 {
                            gs[end - 3] += gy; let mut dx = vec![0f32; n];
                            for i in 0..s.h {
                                let z = f.z[i]; gs[at + s.h + i] += gy * z.clamp(0., 1.);
                                // A small slope outside the range keeps units alive.
                                let gz = gy * s.p[at + s.h + i] * if (0. ..1.).contains(&z) { 1. } else { 0.01 };
                                gs[at + i] += gz; let q = s.w + i * n;
                                for j in 0..n - 1 { gs[q + j] += gz * f.x[j].clamp(0., 1.); dx[j] += gz * s.p[q + j]; }
                                gs[q + n - 1] += gz * late;
                            }
                            for v in 0..2 { for j in 0..s.w { let x = f.x[v * s.w + j]; let q = dx[v * s.w + j] * if (0. ..1.).contains(&x) { 1. } else { 0.01 }; da[v][j] = q; gs[j] += q; } }
                        }
                        let _ = f.acc; ds.push(da);
                    }
                    (ds, gs, loss)
                }) }).collect(); hs.into_iter().map(|x| x.join().unwrap()).collect()
            });
            // Each thread owns the rows with its remainder.
            std::thread::scope(|sc| { for me in 0..th { let (parts, d, tabs) = (&parts, &d, &tabs); sc.spawn(move || {
                let mut touched: Vec<u32> = Vec::with_capacity(1 << 16);
                let views = if w > 0 { 2 } else { 1 };
                for (c, ix) in idx.chunks(per).enumerate() { for (q, &b) in ix.iter().enumerate() { for v in 0..views { let da = &parts[c].0[q][v]; d.ids(b, v, tabs, |r| if r % th == me { unsafe {
                    let gr = gp.row(r); if gr[C - 3] == 0. { gr[C - 3] = 1.; touched.push(r as u32); } for j in 0..C { if j != C - 3 { gr[j] += da[j]; } }
                } }); } } }
                for &r in &touched { let r = r as usize; let tr = rate * tabs.iter().rev().find(|t| t.at <= r).unwrap().lr; unsafe {
                    let (gr, mr, vr, x) = (gp.row(r), mp.row(r), vp.row(r), tp.row(r)); gr[C - 3] = 0.;
                    for j in 0..C { mr[j] = 0.9 * mr[j] + 0.1 * gr[j]; vr[j] = 0.999 * vr[j] + 0.001 * gr[j] * gr[j]; x[j] -= tr * (mr[j] / b1 / ((vr[j] / b2).sqrt() + 1e-6) + wd * x[j]); gr[j] = 0.; }
                } }
            }); } });
            for (i, p) in s.p.iter_mut().enumerate() { let gr: f32 = parts.iter().map(|q| q.1[i]).sum(); sm[i] = 0.9 * sm[i] + 0.1 * gr; sv[i] = 0.999 * sv[i] + 0.001 * gr * gr; *p -= rate * sm[i] / b1 / ((sv[i] / b2).sqrt() + 1e-6); }
            tot += parts.iter().map(|q| q.2).sum::<f64>();
        }
        if kv.contains_key("v") { eprintln!("epoch {e} loss {:.4} {:.0}s", tot / (train.len() / bs * bs) as f64, clock.elapsed().as_secs_f32()); }
    }
    let tp = Ptr(t.as_mut_ptr()); let n = d.n(); let per = n.div_ceil(th); let mut out = vec![0f32; n];
    std::thread::scope(|sc| for (c, o) in out.chunks_mut(per).enumerate() { let (d, tabs, s) = (&d, &tabs, &s); sc.spawn(move || for (i, y) in o.iter_mut().enumerate() { *y = forward(d, c * per + i, tabs, tp, s, None).y; }); });
    write(&format!("{}.pred", a[3]), &out);
    if num("save", 0.) > 0. { write(&format!("{}.tab", a[3]), &t); write(&format!("{}.net", a[3]), &s.p); }
}
