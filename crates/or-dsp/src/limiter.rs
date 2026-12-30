//! Limiteur de sortie à anticipation : garantit que la crête ne dépasse jamais
//! [`CEILING`], sans la distorsion d'un écrêtage brutal.
//!
//! Le signal est retardé de ~1,5 ms, le temps de baisser le gain en douceur *avant* que la
//! crête n'arrive. Sous le plafond, le signal ressort intact (juste retardé).

use crate::fx::util::time_coef;
use crate::Processor;

/// Plafond : -1 dBFS (marge pour les crêtes entre échantillons du convertisseur).
pub const CEILING: f32 = 0.891_250_9;
const LOOKAHEAD_MS: f32 = 1.5;
const RELEASE_MS: f32 = 80.0;

/// Les trois mémoires circulaires ont la même longueur `n` : le gain appliqué à un
/// échantillon est une moyenne de `n` valeurs qui ont toutes « vu » cet échantillon,
/// donc toutes assez basses pour lui.
#[derive(Debug, Clone, Default)]
pub struct Limiter {
    delay: Vec<f32>,
    wanted: Vec<f32>,
    held: Vec<f32>,
    pos: usize,
    release: f32,
    env: f32,
    sum: f64,
}

impl Limiter {
    /// Gain appliqué en ce moment : 1 = le limiteur ne fait rien.
    pub fn gain(&self) -> f32 {
        (self.sum / self.held.len().max(1) as f64) as f32
    }

    /// Retard ajouté au signal, à déclarer à l'hôte.
    pub fn latency_samples(&self) -> usize {
        self.delay.len().saturating_sub(1)
    }
}

impl Processor for Limiter {
    fn prepare(&mut self, sample_rate: f32) {
        let n = (LOOKAHEAD_MS * 0.001 * sample_rate) as usize + 1;
        self.delay = vec![0.0; n];
        self.wanted = vec![1.0; n];
        self.held = vec![1.0; n];
        self.release = time_coef(RELEASE_MS, sample_rate);
        self.reset();
    }

    fn reset(&mut self) {
        self.delay.fill(0.0);
        self.wanted.fill(1.0);
        self.held.fill(1.0);
        self.pos = 0;
        self.env = 1.0;
        self.sum = self.held.len() as f64;
    }

    #[inline]
    fn process_sample(&mut self, x: f32) -> f32 {
        let n = self.delay.len();
        if n == 0 {
            return x.clamp(-CEILING, CEILING);
        }
        // Un effet qui diverge ne doit pas empoisonner la mémoire du limiteur.
        let x = if x.is_finite() { x } else { 0.0 };
        self.delay[self.pos] = x;
        self.wanted[self.pos] = (CEILING / x.abs().max(CEILING)).min(1.0);

        // Descente immédiate, remontée lente ; la moyenne glissante adoucit la descente.
        let lowest = self.wanted.iter().fold(1.0f32, |a, &b| a.min(b));
        self.env = lowest.min(lowest + self.release * (self.env - lowest));
        self.sum += f64::from(self.env) - f64::from(self.held[self.pos]);
        self.held[self.pos] = self.env;

        self.pos = (self.pos + 1) % n;
        let gain = (self.sum / n as f64) as f32;
        // Le clamp ne rattrape que les erreurs d'arrondi.
        (self.delay[self.pos] * gain).clamp(-CEILING, CEILING)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_exceeds_ceiling_and_does_not_hard_clip() {
        for fs in [44_100.0, 48_000.0, 96_000.0] {
            let mut l = Limiter::default();
            l.prepare(fs);
            let mut last = 0.0;
            for n in 0..fs as usize {
                // Rafales jusqu'à +12 dBFS au milieu d'un signal faible.
                let amp = if n % 9_000 < 3_000 { 4.0 } else { 0.2 };
                let y = l.process_sample(amp * (n as f32 * 0.05).sin());
                assert!(y.abs() <= CEILING);
                // Un écrêtage brutal laisserait des plateaux ; ici une crête touche le plafond
                // sans y rester.
                assert!(y.abs() < CEILING - 1e-6 || y != last, "plateau à {fs} Hz");
                last = y;
            }
        }
    }

    #[test]
    fn quiet_signal_is_only_delayed() {
        let mut l = Limiter::default();
        l.prepare(48_000.0);
        let x: Vec<f32> = (0..2_000).map(|n| 0.8 * (n as f32 * 0.05).sin()).collect();
        let y: Vec<f32> = x.iter().map(|&s| l.process_sample(s)).collect();
        let d = l.latency_samples();
        assert!(x.iter().zip(&y[d..]).all(|(a, b)| (a - b).abs() < 1e-6));
    }

    #[test]
    fn recovers_from_nan() {
        let mut l = Limiter::default();
        l.prepare(48_000.0);
        l.process_sample(f32::NAN);
        l.process_sample(f32::INFINITY);
        assert!((0..500).all(|_| l.process_sample(0.5).is_finite()));
    }
}
