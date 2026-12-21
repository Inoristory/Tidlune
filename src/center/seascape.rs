//! Scalable coastal landscape shared by the cover and the four theme samples.
//! These are opaque DIB pixels (ARGB), not Win32 COLORREFs.
use crate::render::Canvas;

const COASTS: [[u32; 8]; 5] = [
    [0x143758, 0x235778, 0x70bcc5, 0xffe4ac, 0x5998af, 0x327691, 0x1a506f, 0x1a637d],
    [0x255077, 0x80bbef, 0xf0fbff, 0xfffede, 0xacd9ed, 0x7ab6d9, 0x4d86b3, 0x579bca],
    [0x101a39, 0x1b2a65, 0x897ac4, 0xffe5bc, 0x7067aa, 0x444e8f, 0x282f61, 0x233a78],
    [0x733f68, 0xea90a8, 0xffd9bc, 0xfff3cf, 0xe4a4b5, 0xba739a, 0x8c5886, 0xaf6487],
    [0x133f43, 0x32888c, 0xc9eac8, 0xffe5a8, 0x79bfb1, 0x408f87, 0x186663, 0x207a7c],
];

fn mix(a: u32, b: u32, t: f32) -> u32 {
    let k = (t.clamp(0., 1.) * 256.) as i32;
    let chan = |i: u32| ((a >> i) & 255) as i32 * (256 - k) + ((b >> i) & 255) as i32 * k;
    0xff000000 | ((chan(16) >> 8) as u32) << 16 | ((chan(8) >> 8) as u32) << 8 | (chan(0) >> 8) as u32
}

pub(super) fn draw(c: &mut Canvas, r: (i32, i32, i32, i32), radius: i32, style: usize, wide: bool) {
    let (x0, y0, x1, y1) = r;
    let (w, h) = ((x1 - x0) as f32, (y1 - y0) as f32);
    let [base, sky, haze, sun, far, mid, near, sea] = COASTS.get(style).copied().unwrap_or(COASTS[0]);
    let sx = if wide { 0.63 } else { 0.61 };
    let mut cols = Vec::with_capacity(w as usize);
    for i in 0..(x1 - x0) {
        let x = (i as f32 + 0.5) / w;
        let u = (x - sx) * w / h;
        let ridge = |a: f32, b: f32| {
            a + 0.06 * (3.4 * u + b).sin() + 0.028 * (8.2 * u + b).cos() + 0.011 * (17. * u).sin() + 0.004 * (52. * u).sin()
        };
        let peaks = [ridge(0.54, 0.8), ridge(0.59, 1.6) + 0.07 - 0.09 * u.abs().min(2.), ridge(0.72, 1.5) - 0.18 * u.abs().min(2.)];
        let shade = if wide { (1. - (x - 0.29) * 3.6).clamp(0., 1.) } else { 0. };
        cols.push((u, peaks, shade));
    }
    c.rrect_with(r, radius as f32, (y0, y1), false, |x, y| {
        let (u, peaks, shade) = cols[(x - x0) as usize];
        let v = (y - y0) as f32 / h;
        let mut p = mix(sky, haze, v * 1.65);
        let d = (u * u + (v - 0.395).powi(2)).sqrt();
        p = mix(p, sun, (0.45 - d) * 0.6);
        p = mix(p, sun, (0.158 - d) * h + 0.5);
        if style == 2 && v < 0.35 && (x * 103 + y * 257) % 367 == 0 {
            p = mix(p, sun, 0.67);
        }
        for (i, col) in [far, mid, near].iter().enumerate() {
            let cliff = (v - peaks[i]) * h + 0.5;
            if cliff > 0. && (i == 0 || u.abs() > 0.15 && v < 0.62 + i as f32 * 0.035) {
                p = mix(p, *col, cliff);
            }
        }
        if v > 0.615 {
            let k = (v - 0.615) * 2.60;
            p = mix(mix(haze, sea, 0.52), sea, k);
            let shift = (v * 119.).sin() * 0.05;
            let stripe = ((v * 147.).sin() * 0.28 + 0.39).max(0.);
            p = mix(p, sun, (1. - (u + shift).abs() / (0.22 + 0.15 * k)) * stripe * (1. - 0.69 * k));
            if v < 0.77 && v > peaks[2] && u.abs() > 0.36 + (v - 0.615) * 5.5 {
                p = mix(near, sea, (v - 0.615) * 2.);
            }
        }
        mix(p, base, shade)
    });
}
