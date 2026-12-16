//! Turns a raw AI-generated (or hand-drawn) sprite strip on a magenta
//! background into a normalized unit sheet the client can load.
//!
//! ```sh
//! cargo run --release -p realms-client --example import_sheet -- \
//!     raw/soldier_s.png assets/units/soldier_s.png [--frames 4] [--height 112]
//! ```
//!
//! Input: one row of walk frames, any size, on a flat chroma-key background
//! (magenta `#FF00FF` by default; the key is sampled from the corners).
//! Output: RGBA PNG with `frames` cells of `CELL`×`CELL` px side by side
//! (128 px per tile). In every cell the figure is scaled to `height` px, its
//! lowest pixel (the planted foot) sits on row `FOOT_Y` and its head is
//! centred on `CELL / 2`. See `docs/sprites.md` for the full spec.

use macroquad::texture::Image;

const CELL: usize = 160;
const FOOT_Y: usize = 148;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut frames = 4usize;
    let mut height = 112.0f32;
    let mut files = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--frames" => frames = it.next().and_then(|v| v.parse().ok()).expect("--frames N"),
            "--height" => height = it.next().and_then(|v| v.parse().ok()).expect("--height PX"),
            _ => files.push(a.clone()),
        }
    }
    let [input, output] = files.as_slice() else {
        eprintln!("usage: import_sheet <raw.png> <out.png> [--frames N] [--height PX]");
        std::process::exit(2);
    };

    let bytes = std::fs::read(input).expect("cannot read input");
    let img = Image::from_file_with_format(&bytes, None).expect("cannot decode input");
    let (w, h) = (img.width as usize, img.height as usize);
    let src: Vec<[f32; 4]> = img
        .get_image_data()
        .iter()
        .map(|p| {
            [
                p[0] as f32 / 255.0,
                p[1] as f32 / 255.0,
                p[2] as f32 / 255.0,
                p[3] as f32 / 255.0,
            ]
        })
        .collect();
    let keyed = chroma_key(&src, w, h);

    let spans = find_frames(&keyed, w, h, frames);
    // One scale for the whole strip so the frames stay consistent.
    let boxes: Vec<_> = spans
        .iter()
        .map(|&(x0, x1)| bbox(&keyed, w, h, x0, x1))
        .collect();
    let tallest = boxes.iter().map(|b| b.3 - b.1 + 1).max().unwrap_or(1) as f32;
    let scale = height / tallest;
    if scale > 1.0 {
        eprintln!("warning: input is smaller than the target, it will be upscaled ({scale:.2}x)");
    }

    let out_w = CELL * frames;
    let mut out = vec![[0.0f32; 4]; out_w * CELL];
    let mut weight = vec![0.0f32; out_w * CELL];
    for (i, (&(x0, x1), b)) in spans.iter().zip(&boxes).enumerate() {
        // Horizontal anchor: centre of mass of the head (top 35 % of the figure).
        let head_y1 = b.1 + ((b.3 - b.1) as f32 * 0.35) as usize;
        let (mut sx, mut sw) = (0.0, 0.0);
        for y in b.1..=head_y1 {
            for x in x0..x1 {
                let a = keyed[y * w + x][3];
                sx += x as f32 * a;
                sw += a;
            }
        }
        let cx = if sw > 0.0 {
            sx / sw
        } else {
            (b.0 + b.2) as f32 / 2.0
        };
        let foot = b.3 as f32 + 1.0;
        // Box-filter splat: every source pixel adds to the output pixel it lands on.
        for y in 0..h {
            for x in x0..x1 {
                let p = keyed[y * w + x];
                if p[3] <= 0.0 {
                    continue;
                }
                let ox = (CELL / 2) as f32 + (x as f32 + 0.5 - cx) * scale;
                let oy = FOOT_Y as f32 + (y as f32 + 0.5 - foot) * scale;
                if ox < 0.0 || oy < 0.0 || ox >= CELL as f32 || oy >= CELL as f32 {
                    continue;
                }
                let o = oy as usize * out_w + i * CELL + ox as usize;
                for c in 0..3 {
                    out[o][c] += p[c] * p[3];
                }
                out[o][3] += p[3];
                weight[o] += 1.0;
            }
        }
    }
    let mut img = Image::gen_image_color(out_w as u16, CELL as u16, macroquad::color::BLANK);
    // `export_png` writes rows bottom-up, so fill the buffer flipped.
    let data = img.get_image_data_mut();
    for y in 0..CELL {
        for x in 0..out_w {
            let o = y * out_w + x;
            let n = weight[o];
            let px = if n > 0.0 && out[o][3] > 0.0 {
                let a = out[o][3] / n;
                let c = |i: usize| ((out[o][i] / out[o][3]).clamp(0.0, 1.0) * 255.0).round() as u8;
                [c(0), c(1), c(2), (a.clamp(0.0, 1.0) * 255.0).round() as u8]
            } else {
                [0; 4]
            };
            data[(CELL - 1 - y) * out_w + x] = px;
        }
    }
    img.export_png(output);
    println!("{output}: {frames} frames, {out_w}x{CELL}, scale {scale:.3}");
}

/// "Magenta-ness": how much red and blue both exceed green.
fn magenta(p: [f32; 4]) -> f32 {
    p[0].min(p[2]) - p[1]
}

/// Removes a magenta-like background: alpha from how close each pixel is to
/// the key, then un-mixes the key out of the anti-aliased edges (despill).
fn chroma_key(src: &[[f32; 4]], w: usize, h: usize) -> Vec<[f32; 4]> {
    let mut key = [0.0f32; 4];
    let mut n = 0.0;
    for (cx, cy) in [(0, 0), (w - 8, 0), (0, h - 8), (w - 8, h - 8)] {
        for y in cy..cy + 8 {
            for x in cx..cx + 8 {
                for c in 0..3 {
                    key[c] += src[y * w + x][c];
                }
                n += 1.0;
            }
        }
    }
    for c in key.iter_mut().take(3) {
        *c /= n;
    }
    let km = magenta(key).max(0.3);
    src.iter()
        .map(|&p| {
            let raw = (1.0 - magenta(p) / km).clamp(0.0, 1.0);
            // Snap near-key noise to clear and near-solid pixels to solid.
            let a = ((raw - 0.12) / 0.76).clamp(0.0, 1.0) * p[3];
            if a < 0.02 {
                return [0.0; 4];
            }
            let mut out = [0.0, 0.0, 0.0, a];
            for c in 0..3 {
                out[c] = ((p[c] - (1.0 - a) * key[c]) / a).clamp(0.0, 1.0);
            }
            // Despill: red and blue may not exceed green by more than a hint
            // when the pixel was a blend with the key.
            if a < 0.98 {
                let m = magenta(out);
                if m > 0.0 {
                    out[0] -= m;
                    out[2] -= m;
                }
            }
            out
        })
        .collect()
}

/// Splits the strip into `frames` horizontal spans of non-empty columns.
/// Falls back to equal cells when the gaps do not give the expected count.
fn find_frames(px: &[[f32; 4]], w: usize, h: usize, frames: usize) -> Vec<(usize, usize)> {
    let used: Vec<bool> = (0..w)
        .map(|x| (0..h).any(|y| px[y * w + x][3] > 0.5))
        .collect();
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let mut x = 0;
    while x < w {
        if !used[x] {
            x += 1;
            continue;
        }
        let start = x;
        while x < w && used[x] {
            x += 1;
        }
        match spans.last_mut() {
            // Small gaps (between a sword tip and a hand) belong to one figure.
            Some(last) if start - last.1 < w / (frames * 12) => last.1 = x,
            _ => spans.push((start, x)),
        }
    }
    // Drop specks narrower than a few pixels.
    spans.retain(|s| s.1 - s.0 > w / (frames * 20));
    if spans.len() == frames {
        // Give each span the margin up to its neighbours so nothing is cut.
        let mut out = Vec::new();
        for i in 0..frames {
            let x0 = if i == 0 {
                0
            } else {
                (spans[i - 1].1 + spans[i].0) / 2
            };
            let x1 = if i + 1 == frames {
                w
            } else {
                (spans[i].1 + spans[i + 1].0) / 2
            };
            out.push((x0, x1));
        }
        out
    } else {
        eprintln!(
            "warning: found {} figures, expected {frames}; splitting into equal cells",
            spans.len()
        );
        (0..frames)
            .map(|i| (i * w / frames, (i + 1) * w / frames))
            .collect()
    }
}

/// Bounding box `(x0, y0, x1, y1)` (inclusive) of solid pixels in a span.
fn bbox(px: &[[f32; 4]], w: usize, h: usize, x0: usize, x1: usize) -> (usize, usize, usize, usize) {
    let mut b = (usize::MAX, usize::MAX, 0, 0);
    for y in 0..h {
        for x in x0..x1 {
            if px[y * w + x][3] > 0.5 {
                b.0 = b.0.min(x);
                b.1 = b.1.min(y);
                b.2 = b.2.max(x);
                b.3 = b.3.max(y);
            }
        }
    }
    if b.0 == usize::MAX {
        (x0, 0, x1 - 1, h - 1)
    } else {
        b
    }
}
