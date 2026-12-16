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
//! Output: RGBA PNG with `frames` cells of `cell`×`cell` px side by side
//! (128 px per tile; `cell` is 160 unless `--cell` says otherwise, for units
//! wider than a foot soldier: the client reads the cell size from the sheet's
//! height). In every cell the figure is scaled to `height` px, its lowest pixel
//! (the planted foot) sits on row `foot_y(cell)` and its head is centred on
//! `cell / 2`. See `docs/sprites.md` for the full spec.
//!
//! **Grid mode** (`--rows se,e,ne,n`): the input holds one strip per view,
//! stacked top to bottom in the order given (the image `sheets <unit>` makes
//! in the Gemini chat). Each row is cut out and imported as its own sheet;
//! `<out.png>` must then contain `{view}`, for example
//! `assets/units/pikeman_{view}.png`. `--save-bands assets/raw/pikeman_{view}.png`
//! also writes every row as its own raw PNG, so the repo keeps one raw file per
//! view whatever way the art was made.
//!
//! **Building mode** (`--building SIZE`): the input is ONE building on magenta.
//! The figure is scaled so its width is `SIZE` tiles (the footprint, 128 px per
//! tile), its bottom edge becomes the bottom of the image and the rest rises
//! above the footprint as the overhang. Output: RGBA PNG `SIZE*128` px wide and
//! `(SIZE + overhang)*128` px tall; the client derives the overhang from the
//! height. `SIZE` is the building's footprint from `crates/sim/src/data.rs`.

use macroquad::texture::Image;

/// Default cell size; the planted foot sits at 37/40 of the cell height
/// (row 148 of 160), the same rule `client/src/sheets.rs` applies.
const CELL: usize = 160;

fn foot_y(cell: usize) -> usize {
    cell * 37 / 40
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut frames = 4usize;
    let mut height = 112.0f32;
    let mut cell = CELL;
    let mut rows: Vec<String> = Vec::new();
    let mut save_bands: Option<String> = None;
    let mut building: Option<usize> = None;
    let mut files = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--frames" => frames = it.next().and_then(|v| v.parse().ok()).expect("--frames N"),
            "--height" => height = it.next().and_then(|v| v.parse().ok()).expect("--height PX"),
            "--cell" => cell = it.next().and_then(|v| v.parse().ok()).expect("--cell PX"),
            "--rows" => {
                let v = it.next().expect("--rows view,view,...");
                rows = v.split(',').map(|r| r.trim().to_lowercase()).collect();
            }
            "--building" => {
                building = Some(
                    it.next()
                        .and_then(|v| v.parse().ok())
                        .expect("--building SIZE"),
                )
            }
            "--save-bands" => save_bands = Some(it.next().expect("--save-bands PATTERN").clone()),
            _ => files.push(a.clone()),
        }
    }
    let [input, output] = files.as_slice() else {
        eprintln!(
            "usage: import_sheet <raw.png> <out.png> [--frames N] [--height PX] [--cell PX]\n       \
             import_sheet <grid.png> <out_{{view}}.png> --rows se,e,ne,n [--save-bands raw_{{view}}.png]\n       \
             import_sheet <building.png> <out.png> --building SIZE"
        );
        std::process::exit(2);
    };

    assert!(
        cell.is_multiple_of(8) && cell >= 96,
        "--cell must be a multiple of 8, at least 96"
    );
    let bytes = std::fs::read(input).expect("cannot read input");
    let img = Image::from_file_with_format(&bytes, None).expect("cannot decode input");
    let (w, h) = (img.width as usize, img.height as usize);
    let rgba = img.get_image_data();
    let src: Vec<[f32; 4]> = rgba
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

    if let Some(size) = building {
        import_building(&keyed, w, h, size, output);
        return;
    }
    if rows.is_empty() {
        import_strip(&keyed, w, h, frames, height, cell, output);
        return;
    }
    assert!(
        output.contains("{view}"),
        "with --rows the output path must contain {{view}}"
    );
    let bands = find_bands(&keyed, w, h, rows.len());
    for (view, &(y0, y1)) in rows.iter().zip(&bands) {
        if let Some(pattern) = &save_bands {
            let path = pattern.replace("{view}", view);
            let raw: Vec<[u8; 4]> = rgba[y0 * w..y1 * w].to_vec();
            write_png(&path, w, y1 - y0, &raw);
            println!("{path}: raw row {view}, {w}x{}", y1 - y0);
        }
        let band = &keyed[y0 * w..y1 * w];
        import_strip(
            band,
            w,
            y1 - y0,
            frames,
            height,
            cell,
            &output.replace("{view}", view),
        );
    }
}

/// Normalizes one keyed strip of `frames` figures and writes the sheet.
fn import_strip(
    keyed: &[[f32; 4]],
    w: usize,
    h: usize,
    frames: usize,
    height: f32,
    cell: usize,
    output: &str,
) {
    let spans = find_frames(keyed, w, h, frames);
    // One scale for the whole strip so the frames stay consistent.
    let boxes: Vec<_> = spans
        .iter()
        .map(|&(x0, x1)| bbox(keyed, w, h, x0, x1))
        .collect();
    let tallest = boxes.iter().map(|b| b.3 - b.1 + 1).max().unwrap_or(1) as f32;
    let scale = height / tallest;
    if scale > 1.0 {
        eprintln!("warning: input is smaller than the target, it will be upscaled ({scale:.2}x)");
    }

    let out_w = cell * frames;
    let mut out = vec![[0.0f32; 4]; out_w * cell];
    let mut weight = vec![0.0f32; out_w * cell];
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
                let ox = (cell / 2) as f32 + (x as f32 + 0.5 - cx) * scale;
                let oy = foot_y(cell) as f32 + (y as f32 + 0.5 - foot) * scale;
                if ox < 0.0 || oy < 0.0 || ox >= cell as f32 || oy >= cell as f32 {
                    continue;
                }
                let o = oy as usize * out_w + i * cell + ox as usize;
                for c in 0..3 {
                    out[o][c] += p[c] * p[3];
                }
                out[o][3] += p[3];
                weight[o] += 1.0;
            }
        }
    }
    let px = resolve(&out, &weight);
    write_png(output, out_w, cell, &px);
    println!("{output}: {frames} frames, {out_w}x{cell}, scale {scale:.3}");
}

/// Normalizes one keyed building image (see "Building mode" above).
fn import_building(keyed: &[[f32; 4]], w: usize, h: usize, size: usize, output: &str) {
    const PPU: usize = 128;
    let b = bbox(keyed, w, h, 0, w);
    let (bw, bh) = ((b.2 - b.0 + 1) as f32, (b.3 - b.1 + 1) as f32);
    let out_w = size * PPU;
    let scale = out_w as f32 / bw;
    if scale > 1.0 {
        eprintln!("warning: input is smaller than the target, it will be upscaled ({scale:.2}x)");
    }
    // Flat buildings (farm) may be lower than their footprint: pad the top.
    let mut out_h = ((bh * scale).ceil() as usize).max(out_w);
    out_h += out_h % 2;
    let mut out = vec![[0.0f32; 4]; out_w * out_h];
    let mut weight = vec![0.0f32; out_w * out_h];
    let bottom = (b.3 + 1) as f32;
    for y in b.1..=b.3 {
        for x in b.0..=b.2 {
            let p = keyed[y * w + x];
            if p[3] <= 0.0 {
                continue;
            }
            let ox = (x as f32 + 0.5 - b.0 as f32) * scale;
            let oy = out_h as f32 + (y as f32 + 0.5 - bottom) * scale;
            if ox < 0.0 || oy < 0.0 || ox >= out_w as f32 || oy >= out_h as f32 {
                continue;
            }
            let o = oy as usize * out_w + ox as usize;
            for c in 0..3 {
                out[o][c] += p[c] * p[3];
            }
            out[o][3] += p[3];
            weight[o] += 1.0;
        }
    }
    let px = resolve(&out, &weight);
    write_png(output, out_w, out_h, &px);
    let overhang = out_h as f32 / PPU as f32 - size as f32;
    println!("{output}: building {size}x{size} tiles, {out_w}x{out_h}, overhang {overhang:.2}, scale {scale:.3}");
}

/// Turns accumulated premultiplied colour and per-pixel sample counts into
/// straight-alpha RGBA8.
fn resolve(out: &[[f32; 4]], weight: &[f32]) -> Vec<[u8; 4]> {
    let mut px = vec![[0u8; 4]; out.len()];
    for (o, dst) in px.iter_mut().enumerate() {
        let n = weight[o];
        if n > 0.0 && out[o][3] > 0.0 {
            let a = out[o][3] / n;
            let c = |i: usize| ((out[o][i] / out[o][3]).clamp(0.0, 1.0) * 255.0).round() as u8;
            *dst = [c(0), c(1), c(2), (a.clamp(0.0, 1.0) * 255.0).round() as u8];
        }
    }
    px
}

/// Writes top-down RGBA pixels as a PNG (`export_png` writes rows bottom-up,
/// so the buffer is filled flipped).
fn write_png(path: &str, w: usize, h: usize, px: &[[u8; 4]]) {
    let mut img = Image::gen_image_color(w as u16, h as u16, macroquad::color::BLANK);
    let data = img.get_image_data_mut();
    for y in 0..h {
        for x in 0..w {
            data[(h - 1 - y) * w + x] = px[y * w + x];
        }
    }
    img.export_png(path);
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
/// Falls back to cutting at the emptiest columns when the gaps do not give the expected count.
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
        // Figures touch (a horse's head against the next frame's lance): cut
        // each boundary at the emptiest column within a third of a cell of
        // the equal-cell position.
        let cell_w = w / frames;
        let ink = |x: usize| (0..h).filter(|&y| px[y * w + x][3] > 0.5).count();
        let mut cuts = vec![0usize];
        for i in 1..frames {
            let mid = i * cell_w;
            let (lo, hi) = (mid - cell_w / 3, mid + cell_w / 3);
            // Ties go to the column nearest the equal-cell position.
            let best = (lo..hi)
                .min_by_key(|&x| (ink(x), x.abs_diff(mid)))
                .unwrap_or(mid);
            cuts.push(best);
        }
        cuts.push(w);
        eprintln!(
            "warning: found {} figures, expected {frames}; cutting at the emptiest columns {:?}",
            spans.len(),
            &cuts[1..frames]
        );
        cuts.windows(2).map(|c| (c[0], c[1])).collect()
    }
}

/// Splits a grid into `rows` vertical spans (`y0..y1`) of non-empty pixel
/// rows. Falls back to equal bands when the gaps do not give the expected count.
fn find_bands(px: &[[f32; 4]], w: usize, h: usize, rows: usize) -> Vec<(usize, usize)> {
    let used: Vec<bool> = (0..h)
        .map(|y| px[y * w..(y + 1) * w].iter().any(|p| p[3] > 0.5))
        .collect();
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let mut y = 0;
    while y < h {
        if !used[y] {
            y += 1;
            continue;
        }
        let start = y;
        while y < h && used[y] {
            y += 1;
        }
        match spans.last_mut() {
            Some(last) if start - last.1 < h / (rows * 60) => last.1 = y,
            _ => spans.push((start, y)),
        }
    }
    spans.retain(|s| s.1 - s.0 > h / (rows * 10));
    if spans.len() == rows {
        (0..rows)
            .map(|i| {
                let y0 = if i == 0 {
                    0
                } else {
                    (spans[i - 1].1 + spans[i].0) / 2
                };
                let y1 = if i + 1 == rows {
                    h
                } else {
                    (spans[i].1 + spans[i + 1].0) / 2
                };
                (y0, y1)
            })
            .collect()
    } else {
        eprintln!(
            "warning: found {} rows, expected {rows}; splitting into equal bands",
            spans.len()
        );
        (0..rows)
            .map(|i| (i * h / rows, (i + 1) * h / rows))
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
