//! Courbes de mouvement et interpolation de taille.

use std::time::{Duration, Instant};

/// Courbe de Bézier cubique façon CSS `cubic-bezier(x1, y1, x2, y2)`.
pub fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32, x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let curve = |a: f32, b: f32, t: f32| {
        let u = 1.0 - t;
        3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t
    };
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..32 {
        let mid = (lo + hi) * 0.5;
        if curve(x1, x2, mid) < x {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    curve(y1, y2, (lo + hi) * 0.5)
}

/// Décélération de Windows 11 (« point to point »), sans rebond.
pub fn decelerate(x: f32) -> f32 {
    cubic_bezier(0.0, 0.0, 0.0, 1.0, x)
}

/// Apparition douce du contenu.
pub fn ease_out(x: f32) -> f32 {
    cubic_bezier(0.2, 0.0, 0.0, 1.0, x)
}

/// Durée de transformation de la pastille (courbe Windows, 333 ms).
pub const MORPH: Duration = Duration::from_millis(333);

/// Interpolation d'une taille (largeur, hauteur) vers une cible.
#[derive(Clone, Copy, Debug)]
pub struct Tween {
    from: (f32, f32),
    to: (f32, f32),
    start: Instant,
    dur: Duration,
}

impl Tween {
    pub fn new(from: (f32, f32), to: (f32, f32), now: Instant, dur: Duration) -> Self {
        Self {
            from,
            to,
            start: now,
            dur,
        }
    }

    /// Taille au temps `now`, et vrai quand l'animation est finie.
    pub fn at(&self, now: Instant) -> ((f32, f32), bool) {
        let t = if self.dur.is_zero() {
            1.0
        } else {
            (now.saturating_duration_since(self.start).as_secs_f32() / self.dur.as_secs_f32()).min(1.0)
        };
        let k = decelerate(t);
        let lerp = |a: f32, b: f32| a + (b - a) * k;
        ((lerp(self.from.0, self.to.0), lerp(self.from.1, self.to.1)), t >= 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bezier_endpoints() {
        assert_eq!(cubic_bezier(0.0, 0.0, 0.0, 1.0, 0.0), 0.0);
        assert_eq!(cubic_bezier(0.0, 0.0, 0.0, 1.0, 1.0), 1.0);
    }

    #[test]
    fn decelerate_is_fast_then_slow() {
        // x = t³ et y = 3(1-t)t² + t³ : à mi-temps on a déjà parcouru bien plus de la moitié.
        assert!(decelerate(0.5) > 0.85);
        assert!(decelerate(0.1) > decelerate(0.05));
    }
}
