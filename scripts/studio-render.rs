//! Rend les images du rack (thèmes Uneri et Vista) et le fond du DMG, par lancer de
//! rayons, sans dépendance ni photo.
//! Usage : bash scripts/studio-render.sh  (rustc + ffmpeg + cwebp)
use std::io::Write;
use std::ops::{Add, Mul, Sub};

#[derive(Clone, Copy)]
struct V(f32, f32, f32);
impl Add for V { type Output = V; fn add(self, o: V) -> V { V(self.0 + o.0, self.1 + o.1, self.2 + o.2) } }
impl Sub for V { type Output = V; fn sub(self, o: V) -> V { V(self.0 - o.0, self.1 - o.1, self.2 - o.2) } }
impl Mul<f32> for V { type Output = V; fn mul(self, k: f32) -> V { V(self.0 * k, self.1 * k, self.2 * k) } }
impl Mul<V> for V { type Output = V; fn mul(self, o: V) -> V { V(self.0 * o.0, self.1 * o.1, self.2 * o.2) } }
impl V {
    fn dot(self, o: V) -> f32 { self.0 * o.0 + self.1 * o.1 + self.2 * o.2 }
    fn len(self) -> f32 { self.dot(self).sqrt() }
    fn norm(self) -> V { self * (1.0 / self.len().max(1e-9)) }
}
fn g(x: f32) -> V { V(x, x, x) }

struct Rng(u32);
impl Rng {
    fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / 16_777_216.0
    }
    fn sphere(&mut self) -> V {
        let z = 2.0 * self.f() - 1.0;
        let a = std::f32::consts::TAU * self.f();
        let r = (1.0 - z * z).sqrt();
        V(r * a.cos(), r * a.sin(), z)
    }
}
fn hash(x: i32, y: i32, z: i32) -> f32 {
    let mut h = (x.wrapping_mul(374761393)).wrapping_add(y.wrapping_mul(668265263)).wrapping_add(z.wrapping_mul(2147483647)) as u32;
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    ((h ^ (h >> 16)) & 0xffffff) as f32 / 16_777_215.0
}
fn noise(p: V) -> f32 {
    let (x, y, z) = (p.0.floor(), p.1.floor(), p.2.floor());
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (fx, fy, fz) = (s(p.0 - x), s(p.1 - y), s(p.2 - z));
    let (x, y, z) = (x as i32, y as i32, z as i32);
    let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let q = |z| l(l(hash(x, y, z), hash(x + 1, y, z), fx), l(hash(x, y + 1, z), hash(x + 1, y + 1, z), fx), fy);
    l(q(z), q(z + 1), fz)
}
fn fbm(p: V) -> f32 { noise(p) * 0.5 + noise(p * 2.03) * 0.27 + noise(p * 4.1) * 0.15 + noise(p * 8.3) * 0.08 }
fn mixv(a: V, b: V, t: f32) -> V { a + (b - a) * t.clamp(0.0, 1.0) }

fn rbox(p: V, b: V, r: f32) -> f32 {
    let q = V(p.0.abs() - b.0 + r, p.1.abs() - b.1 + r, p.2.abs() - b.2 + r);
    V(q.0.max(0.0), q.1.max(0.0), q.2.max(0.0)).len() + q.0.max(q.1).max(q.2).min(0.0) - r
}
/// Cylindre d'axe z, bord arrondi.
fn cyl(p: V, rad: f32, h: f32, r: f32) -> f32 {
    let (a, b) = ((p.0 * p.0 + p.1 * p.1).sqrt() - rad + r, p.2.abs() - h + r);
    a.max(b).min(0.0) + (a.max(0.0).powi(2) + b.max(0.0).powi(2)).sqrt() - r
}
fn smax(a: f32, b: f32, k: f32) -> f32 { let h = (k - (a - b).abs()).max(0.0) / k; a.max(b) + h * h * k * 0.25 }

#[derive(Clone, Copy)]
struct Mat { col: V, metal: f32, rough: f32, spun: bool }
fn m(col: V, metal: f32, rough: f32) -> Mat { Mat { col, metal, rough, spun: false } }

#[derive(Clone, Copy, PartialEq)]
enum S { Dmg, Rack, Glow, Silk }
/// Scènes éclairées par les grandes boîtes à lumière.
fn lit(s: S) -> bool { matches!(s, S::Dmg | S::Rack | S::Glow) }

fn screw(p: V, r: f32) -> f32 {
    let d = cyl(p, r, 0.03, 0.02);
    d.max(-rbox(V(p.0 * 0.8 + p.1 * 0.6, -p.0 * 0.6 + p.1 * 0.8, p.2 - 0.03), V(r * 0.8, r * 0.16, 0.02), 0.003))
}
fn tolex(p: V) -> f32 { (noise(p * 48.0) - 0.5) * 0.008 + (noise(p * 95.0) - 0.5) * 0.003 }

/// Distance et identifiant de matière.
fn map(s: S, p: V) -> (f32, u8) {
    let min = |a: (f32, u8), b: (f32, u8)| if a.0 < b.0 { a } else { b };
    match s {
        S::Rack | S::Glow => rack(p),
        S::Silk => {
            let (x, y) = (p.0 * 0.62 + 0.35 * (p.1 * 0.9).sin(), p.1 * 0.9 + 0.55 * (p.0 * 0.55 + 0.8).sin());
            let f = 0.75 * (x * 1.35 + 1.1 * (y * 0.8).sin()).sin() + 0.20 * (y * 1.7 + x * 2.1 + 0.7 * (x * 1.3).cos()).sin() + 0.035 * (x * 5.5 + y * 2.4 + 1.5 * (y * 0.9).sin()).sin();
            ((p.2 - f) * 0.4, 46)
        }
        S::Dmg => {
            // Fond de la fenêtre d'installation macOS, 660×420 points.
            let mut d = (9.0, 0);
            let hole = rbox(p - V(0.0, 1.33, 0.0), V(3.02, 0.45, 2.0), 0.08).min(rbox(p - V(0.0, -0.55, 0.0), V(3.02, 1.28, 2.0), 0.12));
            let body = smax(p.2 - 0.34, -hole, 0.14);
            d = min(d, (if body < 0.04 { (body - tolex(p)) * 0.7 } else { body * 0.9 }, 9));
            let q = V(p.0.abs() - 2.87, (p.1 + 0.55).abs() - 1.13, 0.0);
            let edge = V(q.0.max(0.0), q.1.max(0.0), 0.0).len() + q.0.max(q.1).min(0.0) - 0.08;
            d = min(d, (edge.hypot(p.2 - 0.12) - 0.05, 11));
            if p.1 > 0.8 {
                d = min(d, (p.2, 26));
                d = min(d, (screw(V(p.0.abs() - 2.8, p.1 - 1.33, p.2), 0.07), 3));
                let j = p - V(2.3, 1.33, 0.0);
                d = min(d, ((j.0.hypot(j.1) - 0.15).hypot(j.2 - 0.02) - 0.045, 4));
                d = min(d, ((j - V(0.0, 0.0, -0.03)).len() - 0.15, 29));
            } else {
                let (u, v) = (p.0 / 0.052, p.1 / 0.052);
                let (fu, fv) = ((u.fract().abs() - 0.5).abs(), (v.fract().abs() - 0.5).abs());
                let up = if (u.floor() + v.floor()).rem_euclid(2.0) < 1.0 { 0.007 } else { -0.007 };
                let (th, tv) = ((0.5 - fu) * 0.03 + up, (0.5 - fv) * 0.03 - up);
                d = min(d, ((p.2 + 0.02 - th.max(tv)) * 0.55, if th > tv { 27 } else { 28 }));
                // Plaques de laiton sous les noms des icônes.
                d = min(d, (rbox(V(p.0.abs() - 1.65, p.1 + 1.0, p.2 - 0.06), V(0.78, 0.17, 0.04), 0.03), 25));
                // Chevrons : de l'application vers le dossier.
                for x in [-0.82, 0.82] {
                    let c = V(p.0 - x, (p.1 + 0.25).abs(), p.2 - 0.05);
                    let k = (c.0 + c.1 * 0.75).abs() * 0.8 - 0.035;
                    d = min(d, (k.max(c.1 - 0.2).max(c.2.abs() - 0.04) * 0.9, 25));
                }
                let k = dmg_knob(p);
                let a = k.1.atan2(k.0);
                let skirt = cyl(k - V(0.0, 0.0, 0.04), 0.98, 0.12, 0.07);
                let body = cyl(k - V(0.0, 0.0, 0.5), 0.74 + 0.02 * (a * 40.0).cos() - k.2 * 0.07, 0.42, 0.07) * 0.7;
                let cap = cyl(k - V(0.0, 0.0, 0.92), 0.55, 0.05, 0.025);
                let mark = rbox(k - V(0.74, 0.0, 0.14), V(0.2, 0.035, 0.05), 0.01);
                d = min(d, min(min((skirt * 0.52, 1), (mark * 0.52, 30)), min((body * 0.52, 1), (cap * 0.52, 22))));
            }
            d
        }
    }
}
/// Rack moderne : 1 unité = 100 points CSS, image de 1360×880 centrée en (0, 0).
fn hole(p: V, c: (f32, f32), h: (f32, f32), r: f32) -> f32 {
    let q = V((p.0 - c.0).abs() - h.0 + r, (p.1 - c.1).abs() - h.1 + r, 0.0);
    V(q.0.max(0.0), q.1.max(0.0), 0.0).len() + q.0.max(q.1).min(0.0) - r
}
const RK: f32 = 0.50;
/// Scène « floor » : le même rack sans ses boutons (fond des pédales).
static BARE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn bare() -> bool { BARE.load(std::sync::atomic::Ordering::Relaxed) }
fn rack_knob(p: V) -> V {
    let i = ((p.0 + 4.75) / 1.9).round().clamp(0.0, 5.0);
    V(p.0 + 4.75 - i * 1.9, p.1 + 2.86, p.2 - 0.02) * (1.0 / RK)
}
/// Relief du fond : des vagues, aplaties autour des boutons.
fn waves(p: V) -> f32 {
    let u = (p.1 + 0.15 * (p.0 * 2.3).sin() + 0.06 * (p.0 * 5.1 + 1.0).sin()) / 0.17;
    let rib = (((u * 6.2832).cos() + 0.25) * 1.6).clamp(-1.0, 1.0) * 0.5 + 0.5;
    let k = rack_knob(p);
    let flat = if bare() { 1.0 } else { ((k.0.hypot(k.1) - 1.36) * 5.0).clamp(0.0, 1.0) };
    rib * 0.055 * flat
}
fn rack(p: V) -> (f32, u8) {
    let min = |a: (f32, u8), b: (f32, u8)| if a.0 < b.0 { a } else { b };
    let mut d = (p.2 + 1.0, 47);
    let grain = || 0.0; // arêtes nettes : le grain est dans la couleur
    // Corps du haut (écran + barre) et du bas (onglets + rack).
    let up = rbox(p - V(0.0, 1.55, -0.3), V(5.96, 2.71, 0.66), 0.17);
    if up < 0.5 {
        let screen = hole(p, (0.0, 1.84), (5.62, 2.22), 0.16);
        let bar = hole(p, (0.0, -0.77), (4.9, 0.21), 0.21);
        let b = smax(up, -screen, 0.09);
        let b = smax(b, -bar.max(0.16 - p.2), 0.05);
        d = min(d, ((b - grain()) * 0.85, 41));
        d = min(d, (screen.max(p.2 - 0.17), 20));
        d = min(d, (bar.max(p.2 - 0.22), 20));
    } else { d = min(d, (up, 41)); }
    let lo = rbox(p - V(0.0, -2.78, -0.3), V(5.96, 1.54, 0.72), 0.2);
    if lo < 0.5 {
        let tabs = hole(p, (0.0, -1.58), (2.0, 0.19), 0.19);
        let bay = hole(p, (0.0, -3.02), (5.7, 1.14), 0.2);
        let b = smax(lo, -bay.max(-p.2 - 0.2), 0.12);
        let b = smax(b, -tabs.max(0.2 - p.2), 0.05);
        d = min(d, ((b - grain()) * 0.85, 41));
        d = min(d, (tabs.max(p.2 - 0.26), 20));
        d = min(d, (bay.max((p.2 - waves(p)) * 0.55), 42));
        if bare() { return d; }
        // Boutons : jupe, corps moleté, calotte creusée, anneau lumineux au pied.
        let k = rack_knob(p);
        let (a, r) = (k.1.atan2(k.0), k.0.hypot(k.1));
        let collar = cyl(k - V(0.0, 0.0, 0.06), 1.0, 0.10, 0.05);
        let knurl = 0.018 * ((a * 54.0).cos() * 1.4).clamp(-1.0, 1.0);
        let body = cyl(k - V(0.0, 0.0, 0.48), 0.86 + knurl - k.2 * 0.05, 0.42, 0.06) * 0.6;
        let body = smax(body, -((k - V(0.0, 0.0, 7.86)).len() - 7.0), 0.04);
        d = min(d, min((collar * RK, 43), (body * RK, if r < 0.70 && k.2 > 0.7 { 44 } else { 43 })));
        d = min(d, (((r - 1.12).hypot(k.2 - 0.04) - 0.026) * RK, 40));
    } else { d = min(d, (lo - 0.15, 41)); } // les boutons dépassent du corps
    // Jacks coudés et câbles.
    let q = V(p.0.abs(), p.1, p.2);
    if q.0 > 5.7 {
        let j = q - V(6.12, -0.55, -0.05);
        d = min(d, (cyl(V(j.1, j.2, j.0), 0.15, 0.2, 0.03), 45));
        d = min(d, (cyl(V(j.1, j.2, j.0 + 0.12), 0.20, 0.035, 0.015), 3));
        d = min(d, (rbox(q - V(6.38, -0.63, -0.05), V(0.17, 0.25, 0.17), 0.14), 43));
        d = min(d, (cyl(V(q.0 - 6.38, q.2 + 0.05, q.1 + 0.95), 0.12 + 0.012 * (p.1 * 60.0).sin(), 0.14, 0.03) * 0.7, 43));
        let s = -0.98 - p.1;
        let cx = 6.38 - 0.10 * (s * 0.9).sin().powi(2) * if p.0 > 0.0 { 1.6 } else { 1.0 };
        let c = (q.0 - cx).hypot(q.2 + 0.05 + 0.25 * (s * 0.4).clamp(0.0, 1.0)) - 0.082;
        d = min(d, (c.max(p.1 + 0.98) * 0.8, 43));
    }
    d
}
/// Potard du fond de DMG, au milieu entre les deux icônes.
fn dmg_knob(p: V) -> V { V(p.0, p.1 + 0.25, p.2) * (1.0 / 0.52) }
fn mat(id: u8, p: V) -> Mat {
    match id {
        1 => m(g(0.018), 0.0, 0.32),
        3 => m(V(0.62, 0.62, 0.63), 1.0, 0.28),
        4 => m(V(0.9, 0.9, 0.92), 1.0, 0.1),
        9 => m(mixv(V(0.018, 0.060, 0.040), V(0.034, 0.098, 0.066), noise(p * 26.0)), 0.0, 0.46),
        20 => m(g(0.006), 0.0, 0.06),
        22 => Mat { col: V(0.86, 0.87, 0.9), metal: 1.0, rough: 0.16, spun: true },
        26 => m(V(0.80, 0.77, 0.72) * (1.0 + 0.16 * (fbm(V(p.0 * 0.8, p.1 * 70.0, 0.0)) - 0.5)), 1.0, 0.30),
        27 | 28 => {
            let n = noise(V(p.0 * 19.0 * if id == 28 { 0.15 } else { 1.0 }, p.1 * 19.0 * if id == 27 { 0.15 } else { 1.0 }, 2.0));
            let gold = ((if id == 27 { p.0 } else { p.1 }) / 0.052).floor().rem_euclid(12.0) < 1.0;
            m(if gold { V(0.36, 0.25, 0.12) } else { mixv(V(0.42, 0.35, 0.24), V(0.62, 0.55, 0.42), n) }, 0.0, 0.8)
        }
        29 => m(V(0.75, 0.05, 0.02), 0.0, 0.08),
        30 => m(g(0.85), 0.0, 0.4),
        25 => m(V(0.80, 0.62, 0.34) * (1.0 + 0.2 * (fbm(V(p.0 * 1.2, p.1 * 60.0, 0.0)) - 0.5)), 1.0, 0.26),
        11 => m(mixv(V(0.80, 0.72, 0.56), V(0.60, 0.52, 0.38), noise(p * 30.0)), 0.0, 0.45),
        40 => m(g(0.35), 0.0, 0.3),
        41 => m(g(0.058 + 0.008 * fbm(p * 2.0) + 0.012 * noise(p * 70.0)), 0.0, 0.42),
        42 => m(g(0.026), 0.0, 0.34),
        43 => m(g(0.020), 0.0, 0.30),
        44 => Mat { col: g(0.30), metal: 1.0, rough: 0.2, spun: true },
        45 => m(g(0.55), 1.0, 0.22),
        46 => m(g(0.6), 1.0, 0.22),
        47 => m(g(0.085 + 0.03 * fbm(p * 3.0)), 0.0, 0.7),
        _ => m(g(0.5), 0.0, 0.5),
    }
}

/// Boîtes à lumière de la façade : (centre, demi-largeur, demi-hauteur, couleur), face à l'ampli.
const LIGHTS: [(V, f32, f32, V); 3] = [
    (V(-3.5, 8.0, 9.0), 8.5, 3.6, V(8.8, 8.3, 7.5)),
    (V(9.5, 2.5, 10.0), 1.6, 4.5, V(3.0, 3.5, 4.2)),
    (V(1.0, -9.0, 9.0), 6.0, 0.8, V(2.2, 1.7, 1.2)),
];
const RACK_LIGHTS: [(V, f32, f32, V); 3] = [
    (V(-1.5, 8.5, 7.0), 7.5, 2.6, V(8.5, 8.6, 9.0)),
    (V(11.0, 1.0, 6.0), 1.4, 5.0, V(6.0, 6.3, 7.0)),
    (V(-11.0, -1.0, 6.0), 1.2, 5.0, V(4.4, 4.5, 4.8)),
];
fn lights(s: S) -> &'static [(V, f32, f32, V); 3] { if s == S::Rack { &RACK_LIGHTS } else { &LIGHTS } }
/// Éclairage des petits objets, vus dans toutes les directions.
fn env(s: S, o: V, d: V, direct: bool) -> V {
    if s == S::Glow { return g(0.0); }
    if s == S::Silk {
        let b = |c: V, w: f32, k: f32| k * ((d.dot(c.norm()) - w) / (1.0 - w)).clamp(0.0, 1.0).powi(2);
        return g(0.012 + b(V(-0.5, 0.75, 0.55), 0.45, 1.5) + b(V(0.9, -0.3, 0.45), 0.55, 1.1) + b(V(0.1, -0.95, 0.3), 0.6, 0.6));
    }
    if lit(s) {
        let mut c = if s == S::Rack { g(-0.045) } else { g(0.0) } + g(0.10) + V(0.10, 0.105, 0.12) * (d.1 * 0.5 + 0.5);
        if direct {
            for &(p, w, h, k) in lights(s) {
                let t = (p.2 - o.2) / d.2;
                if d.2 <= 0.0 { continue; }
                let q = o + d * t - p;
                // Bord adouci : une vraie boîte à lumière est moins vive sur ses bords.
                let e = ((w - q.0.abs()) / (w * 0.8)).clamp(0.0, 1.0) * ((h - q.1.abs()) / (h * 0.8)).clamp(0.0, 1.0);
                c = c + k * e;
            }
        }
        return c;
    }
    let boxl = |c: V, w: f32, k: f32| { let t = d.dot(c.norm()); V(k, k, k) * (1.0 / (1.0 + (-(t - w) * 40.0).exp())) };
    let grad = 0.10 + 0.16 * (d.1 * 0.5 + 0.5);
    g(grad) + boxl(V(-0.35, 0.75, 0.75), 0.86, 4.6) * V(1.0, 0.95, 0.88) + boxl(V(0.9, 0.1, 0.35), 0.9, 1.5) * V(0.72, 0.85, 1.0)
        + boxl(V(-0.8, -0.5, 0.4), 0.93, 0.7) * V(1.0, 0.7, 0.45)
}

fn march(s: S, o: V, d: V, far: f32) -> Option<(V, u8)> {
    let mut t = 0.002;
    for _ in 0..140 {
        let p = o + d * t;
        let (h, id) = map(s, p);
        if h < 0.0006 + t * 0.00015 { return Some((p, id)); }
        t += h.min(0.6);
        if t > far { return None; }
    }
    None
}
fn normal(s: S, p: V) -> V {
    let e = 0.0016;
    let f = |v: V| map(s, p + v * e).0;
    let (a, b, c, d) = (V(1.0, -1.0, -1.0), V(-1.0, -1.0, 1.0), V(-1.0, 1.0, -1.0), V(1.0, 1.0, 1.0));
    (a * f(a) + b * f(b) + c * f(c) + d * f(d)).norm()
}
fn trace(s: S, mut o: V, mut d: V, far: f32, r: &mut Rng, i: usize, off: (f32, f32)) -> (V, f32) {
    // Au premier impact, tirages répartis régulièrement plutôt qu'au hasard : bien moins de grain.
    let even = |n: usize| ((off.0 + n as f32 * 0.754_877_7).fract(), (off.1 + n as f32 * 0.569_840_3).fract());
    let (mut out, mut thr, mut alpha, mut direct) = (g(0.0), g(1.0), 0.0, true);
    for bounce in 0..4 {
        let Some((p, id)) = march(s, o, d, if bounce == 0 { far } else if lit(s) { 2.5 } else { 9.0 }) else {
            if bounce > 0 { out = out + thr * env(s, o, d, direct); }
            break;
        };
        if bounce == 0 { alpha = 1.0; }
        let mut n = normal(s, p);
        let mt = mat(id, p);
        if s == S::Glow {
            if id == 40 { if direct { out = out + thr * 5.0; } break; }
            // Vise un point au hasard sur l'anneau du bouton le plus proche ou de ses voisins.
            let kn = ((p.0 + 4.75) / 1.9).round() + if bounce == 0 { (i % 3) as f32 } else { (r.f() * 3.0).floor() } - 1.0;
            if (0.0..=5.0).contains(&kn) {
                let a = if bounce == 0 { even(i / 3).0 } else { r.f() } * 6.2832;
                let c = V(-4.75 + kn * 1.9 + 1.13 * RK * a.cos(), -2.86 + 1.13 * RK * a.sin(), 0.075);
                let l = c - p;
                let dist = l.len();
                let l = l * (1.0 / dist);
                let cos = if n.dot(d) > 0.0 { -n.dot(l) } else { n.dot(l) };
                if cos > 0.0 && dist < 2.4 && march(s, p + n * 0.004, l, (dist - 0.04).max(0.003)).is_none() {
                    out = out + thr * (mt.col + g(0.05)) * (3.0 * 0.55 * cos / (dist * dist + 0.03));
                }
            }
        }
        let l = if s == S::Rack { rack_knob(p) } else if s == S::Dmg { dmg_knob(p) } else { p };
        if mt.spun && n.2 > 0.8 && (!lit(s) || id == 22 || id == 44) {
            let rad = V(l.0, l.1, 0.0).norm();
            n = (n + rad * ((r.f() - 0.5) * 1.1 + 0.04 * (noise(V(l.0.hypot(l.1) * 60.0, 0.0, 0.0)) - 0.5))).norm();
        }
        // Métal brossé à l'horizontale : le reflet s'étire à la verticale.
        if id == 21 || id == 25 || id == 26 {
            let k = r.f() + r.f() + r.f() - 1.5;
            n = (n + V(0.0, k * 0.42 + 0.08 * (noise(V(p.0 * 0.7, p.1 * 130.0, 1.0)) - 0.5), 0.0)).norm();
        }
        if n.dot(d) > 0.0 { n = n * -1.0; }
        o = p + n * 0.004;
        let f0 = 0.04 + 0.96 * (1.0 + n.dot(d)).max(0.0).powi(5) * (1.0 - mt.rough).max(0.1);
        // Rack : au premier impact, reflet et diffus sont tirés à parts égales (moins de grain).
        let metal = mt.metal > r.f();
        let pick = if metal { 1.0 } else if s == S::Rack && bounce == 0 { 0.5 } else { f0 };
        let spec = if pick == 0.5 { i % 2 == 0 } else { r.f() < pick };
        if !metal { thr = thr * if spec { f0 / pick } else { (1.0 - f0) / (1.0 - pick) }; }
        if spec {
            let rd = (d - n * (2.0 * n.dot(d)) + r.sphere() * (mt.rough * mt.rough)).norm();
            if mt.metal > 0.5 { thr = thr * mt.col; }
            if rd.dot(n) <= 0.0 { break; }
            d = rd;
            direct = true;
        } else {
            thr = thr * mt.col;
            d = (n + r.sphere()).norm();
            if s == S::Glow { direct = false; }
            if lit(s) && s != S::Glow {
                // Vise une boîte à lumière au hasard : ombres douces, peu de bruit.
                let (j, a, b) = if s == S::Rack && bounce == 0 { let e = even(i / 6); (i / 2 % 3, e.0, e.1) } else { ((r.f() * 2.999) as usize, r.f(), r.f()) };
                let (c, w, h, k) = lights(s)[j];
                let (a, b) = (a * 2.0 - 1.0, b * 2.0 - 1.0);
                let e = ((1.0 - a.abs()) / 0.8).min(1.0) * ((1.0 - b.abs()) / 0.8).min(1.0);
                let l = c + V(a * w, b * h, 0.0) - o;
                let dist = l.len();
                let l = l * (1.0 / dist);
                let cos = n.dot(l);
                if cos > 0.0 && l.2 > 0.0 && march(s, o, l, 2.5).is_none() {
                    out = out + thr * k * (e * 3.0 * 4.0 * w * h * cos * l.2 / (dist * dist * 3.1416));
                }
                direct = false;
            }
        }
    }
    (out, alpha)
}

/// Distance de la caméra à la façade.
const CAM: f32 = 40.0;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    // (scène, largeur, hauteur, demi-largeur visible, échantillons)
    let (s, w, h, half, spp) = match a[1].as_str() {
        "dmg" => (S::Dmg, 1320, 840, 3.3, 160),
        "rack" => (S::Rack, 2720, 1760, 6.8, 96),
        "floor" => { BARE.store(true, std::sync::atomic::Ordering::Relaxed); (S::Rack, 2720, 1760, 6.8, 96) }
        "glow" => (S::Glow, 1360, 880, 6.8, 96),
        "silk" => (S::Silk, 1688, 666, 5.62, 64),
        x => panic!("scène inconnue {}", x),
    };
    // Quatrième argument : division de la taille, pour les brouillons.
    let k = a.get(4).map_or(1, |x| x.parse().unwrap());
    let (w, h) = (w / k, h / k);
    let spp = a.get(3).map_or(spp, |x| x.parse().unwrap());
    let next = std::sync::atomic::AtomicUsize::new(0);
    let rows = std::sync::Mutex::new(vec![Vec::new(); h]);
    std::thread::scope(|sc| {
        for _ in 0..std::thread::available_parallelism().unwrap().get() {
            sc.spawn(|| loop {
                let y = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if y >= h { break; }
                let mut row = Vec::with_capacity(w * 4);
                for x in 0..w {
                    let mut r = Rng((x as u32 * 1973 + y as u32 * 9277 + 89173) | 1);
                    for _ in 0..4 { r.f(); }
                    let off = (r.f(), r.f());
                    let (mut c, mut al) = (g(0.0), 0.0);
                    for i in 0..spp {
                        let u = (x as f32 + r.f()) / w as f32 * 2.0 - 1.0;
                        let v = (1.0 - (y as f32 + r.f()) / h as f32 * 2.0) * h as f32 / w as f32;
                        let (o, d, far) = if lit(s) {
                            // Objectif long, net sur le panneau (z = 0).
                            let d = V(u * half, v * half, -CAM).norm();
                            (V(0.0, 0.0, CAM) + d * (CAM - 1.2), d, 4.0)
                        } else {
                            (V(u * half, v * half, 3.0), V(0.0, 0.0, -1.0), 9.0)
                        };
                        let (k, q) = trace(s, o, d, far, &mut r, i, off);
                        // Coupe les lucioles (points isolés trop clairs).
                        c = c + V(k.0.min(6.0), k.1.min(6.0), k.2.min(6.0));
                        al += q;
                    }
                    let n = f32::max(al, 1.0);
                    for k in [c.0, c.1, c.2] {
                        let k = k / n * 1.15;
                        let k = (k * (2.51 * k + 0.03)) / (k * (2.43 * k + 0.59) + 0.14); // ACES
                        row.push((k.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0 + 0.5) as u8);
                    }
                    row.push((al / spp as f32 * 255.0) as u8);
                }
                rows.lock().unwrap()[y] = row;
            });
        }
    });
    let mut f = std::fs::File::create(&a[2]).unwrap();
    for row in rows.into_inner().unwrap() { f.write_all(&row).unwrap(); }
    println!("{w}x{h}");
}
