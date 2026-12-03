//! Rend les images du thème « Studio » (lancer de rayons, sans dépendance ni photo).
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
enum S { KnobPedal, Foot, Pedal, Face, Dmg }
/// Scènes éclairées par les grandes boîtes à lumière.
fn lit(s: S) -> bool { matches!(s, S::Face | S::Dmg) }

fn screw(p: V, r: f32) -> f32 {
    let d = cyl(p, r, 0.03, 0.02);
    d.max(-rbox(V(p.0 * 0.8 + p.1 * 0.6, -p.0 * 0.6 + p.1 * 0.8, p.2 - 0.03), V(r * 0.8, r * 0.16, 0.02), 0.003))
}
fn tolex(p: V) -> f32 { (noise(p * 48.0) - 0.5) * 0.008 + (noise(p * 95.0) - 0.5) * 0.003 }

/// Distance et identifiant de matière.
fn map(s: S, p: V) -> (f32, u8) {
    let min = |a: (f32, u8), b: (f32, u8)| if a.0 < b.0 { a } else { b };
    match s {
        S::KnobPedal => {
            let a = p.1.atan2(p.0);
            let flute = 0.035 * (a * 18.0).cos().max(-0.4);
            let body = cyl(p - V(0.0, 0.0, 0.4), 0.9 + flute - p.2 * 0.16, 0.4, 0.12) * 0.5;
            let dish = (p - V(0.0, 0.0, 2.55)).len() - 1.82;
            (smax(body, -dish, 0.05), 1)
        }
        S::Foot => {
            let a = (p.1.atan2(p.0) + 6.283).rem_euclid(1.0472) - 0.5236;
            let r = (p.0 * p.0 + p.1 * p.1).sqrt();
            let washer = cyl(p, 0.95, 0.04, 0.02);
            let nut = smax((r * a.cos() - 0.74).max((p.2 - 0.2).abs() - 0.13), (p.2 - 0.33) + (r - 0.74) * 0.5, 0.03);
            let thread = cyl(p - V(0.0, 0.0, 0.4), 0.55 + 0.012 * (p.2 * 90.0).sin(), 0.2, 0.02) * 0.7;
            let cap = smax(cyl(p - V(0.0, 0.0, 0.8), 0.5, 0.3, 0.08), (p - V(0.0, 0.0, 0.1)).len() - 1.02, 0.06);
            min(min((washer, 3), (nut * 0.8, 3)), min((thread, 3), (cap, 4)))
        }
        S::Pedal => {
            let grain = (noise(p * 70.0) - 0.5) * 0.0022;
            let d = rbox(p, V(0.86, 1.31, 0.3), 0.11) - grain;
            let q = V(p.0.abs() - 0.76, p.1.abs() - 1.21, p.2 - 0.3);
            let hole = cyl(q, 0.055, 0.06, 0.01);
            min((d.max(-hole) * 0.8, 8), (screw(q + V(0.0, 0.0, 0.01), 0.05), 3))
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
        S::Face => {
            // Façade d'ampli : 1 unité = 100 points CSS, centre de l'écran en (0, 0), panneau en z = 0.
            let mut d = (9.0, 0);
            // Caisse gainée autour de deux ouvertures (panneau, toile).
            let hole = rbox(p - V(0.0, 1.95, 0.0), V(6.12, 1.72, 2.0), 0.10)
                .min(rbox(p - V(0.0, -1.75, 0.0), V(6.12, 1.88, 2.0), 0.14));
            let body = smax(p.2 - 0.34, -hole, 0.16);
            if body < 0.04 { d = min(d, ((body - tolex(p)) * 0.7, 9)); } else { d = min(d, (body * 0.9, 9)); }
            // Passepoil autour de la toile.
            let q = V(p.0.abs() - 5.95, (p.1 + 1.75).abs() - 1.71, 0.0);
            let edge = V(q.0.max(0.0), q.1.max(0.0), 0.0).len() + q.0.max(q.1).min(0.0) - 0.08;
            d = min(d, (edge.hypot(p.2 - 0.12) - 0.055, 11));
            if p.1 > 0.05 {
                // Panneau et ses trois fenêtres en creux.
                let mut plate = p.2.max(-p.2 - 0.3);
                for (x, w) in WINDOWS {
                    plate = smax(plate, -rbox(p - V(x, 0.95, 0.0), V(w, 0.46, 0.14), 0.06), 0.025);
                    let rim = rbox(p - V(x, 0.95, 0.0), V(w + 0.035, 0.495, 0.035), 0.03);
                    d = min(d, (rim.max(-rbox(p - V(x, 0.95, 0.0), V(w, 0.46, 0.2), 0.06)), 2));
                    d = min(d, (rbox(p - V(x, 0.95, -0.13), V(w + 0.1, 0.55, 0.02), 0.0), 20));
                }
                d = min(d, (plate * 0.9, 21));
                // Six potards, à pas régulier.
                let k = knob_local(p);
                let a = k.1.atan2(k.0);
                let skirt = cyl(k - V(0.0, 0.0, 0.04), 0.98, 0.12, 0.07);
                let body = cyl(k - V(0.0, 0.0, 0.5), 0.74 + 0.02 * (a * 40.0).cos() - k.2 * 0.07, 0.42, 0.07) * 0.7;
                let cap = cyl(k - V(0.0, 0.0, 0.92), 0.55, 0.05, 0.025);
                d = min(d, min((skirt * KR, 1), min((body * KR, 1), (cap * KR, 22))));
                d = min(d, (screw(V(p.0.abs() - 5.85, (p.1 - 1.95).abs() - 1.5, p.2), 0.075), 3));
                // Voyant : bague chromée.
                let j = p - V(-4.95, 2.9, 0.0);
                d = min(d, ((j.0.hypot(j.1) - 0.19).hypot(j.2 - 0.02) - 0.055, 4));
            } else {
                // Toile tissée : fils verticaux et horizontaux qui se croisent.
                let (u, v) = (p.0 / 0.052, p.1 / 0.052);
                let (fu, fv) = ((u.fract().abs() - 0.5).abs(), (v.fract().abs() - 0.5).abs());
                let up = if (u.floor() + v.floor()).rem_euclid(2.0) < 1.0 { 1.0 } else { -1.0 };
                let bulge = speaker_bulge(p);
                let th = (0.5 - fu) * 0.03 + up * 0.007;
                let tv = (0.5 - fv) * 0.03 - up * 0.007;
                d = min(d, ((p.2 + 0.02 - bulge - th.max(tv)) * 0.55, if th > tv { 23 } else { 24 }));
                // Plaque du nom.
                let b = p - V(-4.45, -0.62, 0.08);
                d = min(d, (rbox(b, V(1.25, 0.33, 0.05), 0.04), 25));
                d = min(d, (screw(V(b.0.abs() - 1.12, b.1, b.2 - 0.05), 0.05), 3));
            }
            d
        }
    }
}
/// Potard du fond de DMG, au milieu entre les deux icônes.
fn dmg_knob(p: V) -> V { V(p.0, p.1 + 0.25, p.2) * (1.0 / 0.52) }
/// Fenêtres du panneau : (centre x, demi-largeur).
const WINDOWS: [(f32, f32); 3] = [(-4.35, 1.2), (0.0, 2.8), (4.35, 1.2)];
/// Rayon d'un potard de la façade.
const KR: f32 = 0.47;
fn knob_local(p: V) -> V {
    let i = ((p.0 + 3.8) / 1.18).round().clamp(0.0, 5.0);
    V(p.0 + 3.8 - i * 1.18, p.1 - 2.9, p.2) * (1.0 / KR)
}
fn speaker_bulge(p: V) -> f32 {
    let r = V(p.0.abs() - 2.95, p.1 + 1.75, 0.0).len();
    -0.035 * (1.0 - ((r - 1.45) * 6.0).clamp(0.0, 1.0)) + 0.02 * (1.0 - ((r - 1.62).abs() * 9.0).min(1.0))
}
fn mat(id: u8, p: V) -> Mat {
    match id {
        1 => m(g(0.018), 0.0, 0.32),
        2 => Mat { col: V(0.86, 0.87, 0.9), metal: 1.0, rough: 0.16, spun: true },
        3 => m(V(0.62, 0.62, 0.63), 1.0, 0.28),
        4 => m(V(0.9, 0.9, 0.92), 1.0, 0.1),
        8 => m(g(0.72), 0.15, 0.36),
        9 => m(mixv(V(0.018, 0.060, 0.040), V(0.034, 0.098, 0.066), noise(p * 26.0)), 0.0, 0.46),
        20 => m(g(0.006), 0.0, 0.06),
        21 => {
            let streak = fbm(V(p.0 * 0.8, p.1 * 70.0, 0.0)) - 0.5;
            let smudge = fbm(p * 1.3) - 0.5;
            let col = V(0.80, 0.77, 0.72) * (1.0 + streak * 0.16 + smudge * 0.10);
            // Ombre sale là où le panneau touche les potards.
            let k = knob_local(p);
            m(col * (0.75 + 0.25 * ((k.0.hypot(k.1) - 0.98) * 6.0).clamp(0.0, 1.0)), 1.0, 0.30)
        }
        22 => Mat { col: V(0.86, 0.87, 0.9), metal: 1.0, rough: 0.16, spun: true },
        23 | 24 => {
            let n = noise(V(p.0 * 19.0 * if id == 24 { 0.15 } else { 1.0 }, p.1 * 19.0 * if id == 23 { 0.15 } else { 1.0 }, 2.0));
            let c = mixv(V(0.42, 0.35, 0.24), V(0.62, 0.55, 0.42), n);
            let gold = ((if id == 23 { p.0 } else { p.1 }) / 0.052).floor().rem_euclid(12.0) < 1.0;
            let c = if gold { V(0.36, 0.25, 0.12) } else { c };
            let r = V(p.0.abs() - 2.95, p.1 + 1.75, 0.0).len();
            m(c * (0.80 + 0.20 * ((r - 1.15) * 1.8).clamp(0.0, 1.0)), 0.0, 0.8)
        }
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
        _ => m(g(0.5), 0.0, 0.5),
    }
}

/// Boîtes à lumière de la façade : (centre, demi-largeur, demi-hauteur, couleur), face à l'ampli.
const LIGHTS: [(V, f32, f32, V); 3] = [
    (V(-3.5, 8.0, 9.0), 8.5, 3.6, V(8.8, 8.3, 7.5)),
    (V(9.5, 2.5, 10.0), 1.6, 4.5, V(3.0, 3.5, 4.2)),
    (V(1.0, -9.0, 9.0), 6.0, 0.8, V(2.2, 1.7, 1.2)),
];
/// Éclairage des petits objets, vus dans toutes les directions.
fn env(s: S, o: V, d: V, direct: bool) -> V {
    if lit(s) {
        let mut c = g(0.10) + V(0.10, 0.105, 0.12) * (d.1 * 0.5 + 0.5);
        if direct {
            for (p, w, h, k) in LIGHTS {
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
fn trace(s: S, mut o: V, mut d: V, far: f32, r: &mut Rng) -> (V, f32) {
    let (mut out, mut thr, mut alpha, mut direct) = (g(0.0), g(1.0), 0.0, true);
    for bounce in 0..4 {
        let Some((p, id)) = march(s, o, d, if bounce == 0 { far } else if lit(s) { 2.5 } else { 9.0 }) else {
            if bounce > 0 { out = out + thr * env(s, o, d, direct); }
            break;
        };
        if bounce == 0 { alpha = 1.0; }
        let mut n = normal(s, p);
        let mt = mat(id, p);
        let l = if s == S::Face { knob_local(p) } else if s == S::Dmg { dmg_knob(p) } else { p };
        if mt.spun && n.2 > 0.8 && (!lit(s) || id == 22) {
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
        let spec = r.f() < if mt.metal > r.f() { 1.0 } else { f0 };
        if spec {
            let rd = (d - n * (2.0 * n.dot(d)) + r.sphere() * (mt.rough * mt.rough)).norm();
            if mt.metal > 0.5 { thr = thr * mt.col; }
            if rd.dot(n) <= 0.0 { break; }
            d = rd;
            direct = true;
        } else {
            thr = thr * mt.col;
            d = (n + r.sphere()).norm();
            if lit(s) {
                // Vise une boîte à lumière au hasard : ombres douces, peu de bruit.
                let (c, w, h, k) = LIGHTS[(r.f() * 2.999) as usize];
                let (a, b) = (r.f() * 2.0 - 1.0, r.f() * 2.0 - 1.0);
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
        "knob-pedal" => (S::KnobPedal, 192, 192, 1.0, 400),
        "foot" => (S::Foot, 192, 192, 1.0, 400),
        "pedal" => (S::Pedal, 400, 600, 0.88, 200),
        "dmg" => (S::Dmg, 1320, 840, 3.3, 160),
        "face" => (S::Face, 2400, 1440, 8.0, 112),
        x => panic!("scène inconnue {}", x),
    };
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
                    let (mut c, mut al) = (g(0.0), 0.0);
                    for _ in 0..spp {
                        let u = (x as f32 + r.f()) / w as f32 * 2.0 - 1.0;
                        let v = (1.0 - (y as f32 + r.f()) / h as f32 * 2.0) * h as f32 / w as f32;
                        let (o, d, far) = if lit(s) {
                            // Objectif long, net sur le panneau (z = 0).
                            let d = V(u * half, v * half, -CAM).norm();
                            (V(0.0, 0.0, CAM) + d * (CAM - 1.2), d, 3.0)
                        } else {
                            (V(u * half, v * half, 3.0), V(0.0, 0.0, -1.0), 9.0)
                        };
                        let (k, q) = trace(s, o, d, far, &mut r);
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
