pub const SPEEDS: [u32; 5] = [0, 120, 220, 350, 500];
pub const DEFAULT_MS: u32 = 350;
pub const REST: f32 = 0.22;
pub const STEP_MS: f32 = 34.;

pub fn step(dt_ms: f32) -> f32 {
    dt_ms.min(STEP_MS)
}

pub fn advance(p: f32, target: f32, dt_ms: f32, ms: u32) -> f32 {
    if ms == 0 {
        return target;
    }
    let s = dt_ms / ms as f32;
    if target > p { (p + s).min(target) } else { (p - s).max(target) }
}

pub fn ease(p: f32) -> f32 {
    p * p * (3. - 2. * p)
}

pub fn ease_out(p: f32) -> f32 {
    1. - (1. - p).powi(3)
}

fn curve(p: f32, opening: bool) -> f32 {
    if opening { ease_out(p) } else { ease(p) }
}

pub fn retarget(p: f32, from: bool, to: bool) -> f32 {
    let e = curve(p, from);
    let (mut lo, mut hi) = (0f32, 1f32);
    for _ in 0..24 {
        let mid = (lo + hi) / 2.;
        if curve(mid, to) < e { lo = mid } else { hi = mid }
    }
    (lo + hi) / 2.
}

pub fn between(from: i32, to: i32, q: f32) -> i32 {
    from + ((to - from) as f32 * ease(q)).round() as i32
}

pub fn height(title: i32, full: i32, p: f32, opening: bool) -> i32 {
    title + ((full - title).max(0) as f32 * curve(p, opening)).round() as i32
}

pub fn opacity(glow: f32) -> u8 {
    ((REST + (1. - REST) * ease(glow)) * 255.).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rolling() {
        assert_eq!(advance(0., 1., 110., 220), 0.5);
        assert_eq!(advance(0.9, 1., 220., 220), 1.);
        assert_eq!(advance(0.1, 0., 220., 220), 0.);
        assert_eq!(advance(0.3, 1., 1., 0), 1.);
        assert_eq!((height(34, 400, 0., false), height(34, 400, 1., false), height(34, 400, 0.5, false)), (34, 400, 217));
        assert!(height(34, 400, 0.1, false) - 34 < 40);
    }

    #[test]
    fn opening_starts_fast_and_reversal_is_continuous() {
        assert!(height(34, 400, 0.1, true) - 34 > 90);
        assert_eq!((height(34, 400, 0., true), height(34, 400, 1., true)), (34, 400));
        for p in [0.1, 0.3, 0.5, 0.8] {
            let q = retarget(p, true, false);
            assert!((curve(p, true) - curve(q, false)).abs() < 1e-4, "p={p}");
            assert!((retarget(q, false, true) - p).abs() < 1e-3);
        }
    }

    #[test]
    fn a_late_frame_never_skips_the_animation() {
        assert_eq!((step(16.7), step(250.)), (16.7, STEP_MS));
        let frames = std::iter::successors(Some(0f32), |p| (*p < 1.).then(|| advance(*p, 1., step(200.), DEFAULT_MS))).count();
        assert!(frames > 10);
    }

    #[test]
    fn a_tab_switch_glides_the_size() {
        assert_eq!((between(200, 400, 0.), between(200, 400, 0.5), between(200, 400, 1.)), (200, 300, 400));
        assert_eq!((between(400, 200, 0.1) > 390, between(400, 200, 1.)), (true, 200));
    }

    #[test]
    fn chameleon_fade() {
        assert_eq!(opacity(1.), 255);
        assert_eq!(opacity(0.), 56);
    }

    #[test]
    fn hover_glow_eases_between_rest_and_full() {
        assert_eq!((opacity(0.), opacity(0.5), opacity(1.)), (56, 156, 255));
    }
}

// The selected cell can change faster than a frame. Retarget from the current
// fraction so quickly crossing two icons never sends either one to full lift.
#[derive(Default)]
pub struct Hover {
    tracks: Vec<(usize, f32, f32, f64)>,
}

impl Hover {
    const MS: f64 = 118.;

    pub fn fraction(&self, i: usize, current: Option<usize>, now: f64) -> f32 {
        let Some(&(_, from, to, start)) = self.tracks.iter().find(|t| t.0 == i) else {
            return if current == Some(i) { 1. } else { 0. };
        };
        let p = ((now - start) / Self::MS).clamp(0., 1.) as f32;
        from + (to - from) * ease(p)
    }

    pub fn retarget(&mut self, old: Option<usize>, new: Option<usize>, now: f64, gradual: bool) {
        if !gradual {
            self.tracks.clear();
            return;
        }
        self.advance(now);
        for i in [old, new].into_iter().flatten() {
            let from = self.fraction(i, old, now);
            let to = if Some(i) == new { 1. } else { 0. };
            self.tracks.retain(|t| t.0 != i);
            if from != to {
                self.tracks.push((i, from, to, now));
            }
        }
    }

    pub fn active(&self) -> bool {
        !self.tracks.is_empty()
    }

    pub fn advance(&mut self, now: f64) {
        self.tracks.retain(|t| now - t.3 < Self::MS);
    }
}

#[cfg(test)]
#[test]
fn hover_retargets_without_jumps_and_stops() {
    let mut motion = Hover::default();
    motion.retarget(None, Some(0), 0., true);
    let a = motion.fraction(0, Some(0), 59.);
    assert_eq!(a, 0.5);
    motion.retarget(Some(0), Some(1), 59., true);
    assert_eq!(motion.fraction(0, Some(1), 59.), a);
    motion.retarget(Some(1), Some(0), 118., true);
    assert_eq!(motion.fraction(0, Some(0), 118.), 0.25);
    assert_eq!(motion.fraction(1, Some(0), 118.), 0.5);
    motion.advance(240.);
    assert!(!motion.active());
    assert_eq!(motion.fraction(0, Some(0), 240.), 1.);
    motion.retarget(Some(0), None, 241., false);
    assert!(!motion.active());
    assert_eq!(motion.fraction(0, None, 241.), 0.);
}
