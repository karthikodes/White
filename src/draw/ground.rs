//! The soft ground of a picture, worked out exactly and rounded once. As layers over each other each one is rounded, and one
//! sees fine rings around every cloud.

use crate::paint::Paint;

type Rgb = [f32; 3];
pub const FROM: &str = "<g id=\"ground\">";
pub const TO: &str = "</g><!--ground-->";

#[derive(Clone)]
struct Cloud {
    /// Middle, and one over the radii up to where it ends, as parts of the picture.
    at: [f32; 4],
    color: Rgb,
}
/// What is needed to know the ground at any place of the picture.
#[derive(Clone)]
pub struct Soft {
    fade: Option<[Rgb; 3]>,
    board: Rgb,
    clouds: Vec<Cloud>,
}

/// Where a value is rounded up and where down: every two by two pixels the same. A finer pattern is no better to the eye, and makes
/// a picture two to three times as heavy.
const STEPS: [[f32; 2]; 2] = [[0.125, 0.625], [0.875, 0.375]];

fn rgb(hex: &str) -> Option<Rgb> {
    let v = u32::from_str_radix(hex.strip_prefix('#').filter(|h| h.len() == 6)?, 16).ok()?;
    Some([(v >> 16) as f32, (v >> 8 & 255) as f32, (v & 255) as f32])
}
fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|c| a[c] + (b[c] - a[c]) * t)
}

impl Soft {
    /// Nothing, if the ground is of one colour.
    pub fn of(paint: &Paint) -> Option<Soft> {
        if paint.fade.is_empty() && paint.clouds.is_empty() {
            return None;
        }
        let fade = match &paint.fade[..] { [a, b, c] => Some([rgb(a)?, rgb(b)?, rgb(c)?]), _ => None };
        let cloud = |(x, y, rx, ry, reach, color): &(f64, f64, f64, f64, f64, String)| Some(Cloud { at: [*x, *y, 1.0 / (rx * reach), 1.0 / (ry * reach)].map(|v| v as f32), color: rgb(color)? });
        Some(Soft { fade, board: rgb(&paint.board)?, clouds: paint.clouds.iter().map(cloud).collect::<Option<_>>()? })
    }

    /// Puts the ground behind some rows of a picture that is `size` large, and leaves only red, green and blue.
    pub fn behind(&self, rows: &[u8], first: u32, (w, h): (u32, u32)) -> Vec<u8> {
        let mut out = Vec::with_capacity(rows.len() / 4 * 3);
        for (k, row) in rows.chunks_exact(w as usize * 4).enumerate() {
            let py = first + k as u32;
            let y = (py as f32 + 0.5) / h as f32;
            let base = match &self.fade {
                Some([a, b, _]) if y < 0.8 => mix(*a, *b, y / 0.8),
                Some([_, b, c]) => mix(*b, *c, (y - 0.8) / 0.2),
                None => self.board,
            };
            // Of the clouds only those that reach this row.
            let near: Vec<(&Cloud, f32)> = self.clouds.iter().map(|c| (c, ((y - c.at[1]) * c.at[3]).powi(2))).filter(|c| c.1 < 1.0).collect();
            for (px, p) in row.chunks_exact(4).enumerate() {
                if p[3] == 255 {
                    out.extend_from_slice(&p[..3]);
                    continue;
                }
                let x = (px as f32 + 0.5) / w as f32;
                let mut c = base;
                for (cloud, down) in &near {
                    let far = ((x - cloud.at[0]) * cloud.at[2]).powi(2) + down;
                    if far < 1.0 {
                        c = mix(c, cloud.color, 1.0 - far.sqrt());
                    }
                }
                let (through, step) = (1.0 - p[3] as f32 / 255.0, STEPS[py as usize % 2][px % 2]);
                out.extend((0..3).map(|k| (p[k] as f32 + c[k] * through + step) as u8));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Over a few pixels the ground is what it should be, to a fifth of the smallest step there is. Without that one sees rings.
    #[test]
    fn the_ground_falls_off_without_rings() {
        let (w, h) = (1600u32, 960u32);
        for look in ["day", "night"] {
            let soft = Soft::of(crate::paint::paint(look)).unwrap();
            let got = soft.behind(&vec![0; (w * h * 4) as usize], 0, (w, h));
            let mean = |x: u32, y: u32, c: usize| (0..8).flat_map(|j| (0..8).map(move |i| (i, j))).map(|(i, j)| got[((y + j) * w + x + i) as usize * 3 + c] as f32).sum::<f32>() / 64.0;
            for y in (8..h - 16).step_by(8) {
                for x in (8..w - 16).step_by(40) {
                    for c in 0..3 {
                        // Between its neighbours on both sides, but for the corner of a cloud.
                        let bend = (mean(x, y, c) - (mean(x - 8, y, c) + mean(x + 8, y, c)) / 2.0).abs();
                        assert!(bend < 0.5, "{look} {x},{y}: {bend}");
                    }
                }
            }
        }
        // Whatever stands on it stays as it is, and a ground of one colour needs none of this.
        let soft = Soft::of(crate::paint::paint("day")).unwrap();
        assert_eq!(soft.behind(&[10, 20, 30, 255], 0, (1, 1)), [10, 20, 30]);
        assert!(Soft::of(crate::paint::paint("notebook")).is_none());
    }
}
