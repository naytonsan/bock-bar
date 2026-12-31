use crate::portable_storage::sanitize_filename;
use ico::{IconDir, IconDirEntry, IconImage, ResourceType};
use image::imageops::{crop_imm, overlay, resize, FilterType};
use image::RgbaImage;
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Options, Tree};
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::{Path, PathBuf};

/// Standard multi-size Windows 11 icon layers (256px is PNG-compressed inside `.ico`).
pub const WINDOWS_ICO_SIZES: &[u32] = &[256, 64, 48, 32, 24, 16];
/// Optional extra transparent margin on each side (~6%) when padding is explicitly enabled.
pub const DEFAULT_PADDING_RATIO: f32 = 0.06;
const ALPHA_TRIM_THRESHOLD: u8 = 8;

/// Supported vector or raster source formats for `.ico` generation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceImageKind {
    Png,
    Svg,
}

/// Detects the source image kind from file extension.
pub fn detect_source_kind(path: &Path) -> Option<SourceImageKind> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "png" => Some(SourceImageKind::Png),
        "svg" => Some(SourceImageKind::Svg),
        _ => None,
    }
}

/// Computes the default destination path `<icons_dir>\<stem>.ico`.
pub fn default_ico_output_path(source: &Path, icons_dir: &Path) -> PathBuf {
    let stem = source
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("icone");
    icons_dir.join(format!("{}.ico", sanitize_filename(stem)))
}

fn inner_canvas_extent(size: u32, apply_padding: bool) -> f32 {
    if apply_padding {
        (size as f32 * (1.0 - 2.0 * DEFAULT_PADDING_RATIO)).max(1.0)
    } else {
        size as f32
    }
}

/// Renders a PNG or SVG file into a square straight-RGBA8 buffer of dimension `size x size`.
pub fn render_rgba_square(source: &Path, size: u32, apply_padding: bool) -> Result<Vec<u8>, String> {
    let kind = detect_source_kind(source)
        .ok_or_else(|| format!("Formato não suportado: {}", source.display()))?;
    match kind {
        SourceImageKind::Png => render_png_square(source, size, apply_padding),
        SourceImageKind::Svg => render_svg_square(source, size, apply_padding),
    }
}

/// Returns the tight non-transparent bounding box `(min_x, min_y, max_x_excl, max_y_excl)`.
///
/// Auto-trimming prevents double padding when source PNG/SVG files already carry empty margins.
pub fn find_alpha_bounding_box(rgba: &[u8], width: u32, height: u32) -> Option<(u32, u32, u32, u32)> {
    let mut min_x = width;
    let mut min_y = height;
    let mut max_x: u32 = 0;
    let mut max_y: u32 = 0;
    let mut found = false;

    for y in 0..height {
        let row_offset = (y * width * 4) as usize;
        for x in 0..width {
            let alpha = rgba[row_offset + (x * 4 + 3) as usize];
            if alpha > ALPHA_TRIM_THRESHOLD {
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x + 1);
                max_y = max_y.max(y + 1);
                found = true;
            }
        }
    }

    if found {
        Some((min_x, min_y, max_x, max_y))
    } else {
        None
    }
}

fn render_png_square(source: &Path, size: u32, apply_padding: bool) -> Result<Vec<u8>, String> {
    let loaded = image::open(source)
        .map_err(|err| format!("Falha ao abrir PNG '{}': {err}", source.display()))?
        .to_rgba8();

    let cropped = if let Some((min_x, min_y, max_x, max_y)) =
        find_alpha_bounding_box(loaded.as_raw(), loaded.width(), loaded.height())
    {
        crop_imm(&loaded, min_x, min_y, max_x - min_x, max_y - min_y).to_image()
    } else {
        loaded
    };

    let src_w = cropped.width().max(1) as f32;
    let src_h = cropped.height().max(1) as f32;
    let max_dim = inner_canvas_extent(size, apply_padding);
    let scale = (max_dim / src_w).min(max_dim / src_h);
    let dst_w = (src_w * scale).round().clamp(1.0, size as f32) as u32;
    let dst_h = (src_h * scale).round().clamp(1.0, size as f32) as u32;

    let resized = resize(&cropped, dst_w, dst_h, FilterType::Lanczos3);
    let mut canvas = RgbaImage::new(size, size);
    let offset_x = ((size - dst_w) / 2) as i64;
    let offset_y = ((size - dst_h) / 2) as i64;
    overlay(&mut canvas, &resized, offset_x, offset_y);
    Ok(canvas.into_raw())
}

fn render_svg_square(source: &Path, size: u32, apply_padding: bool) -> Result<Vec<u8>, String> {
    let bytes = fs::read(source)
        .map_err(|err| format!("Falha ao ler SVG '{}': {err}", source.display()))?;
    let tree = Tree::from_data(&bytes, &Options::default())
        .map_err(|err| format!("SVG inválido '{}': {err}", source.display()))?;

    let bbox = tree.root().bounding_box();
    let (origin_x, origin_y, src_w, src_h) = if bbox.width() > 0.0 && bbox.height() > 0.0 {
        (bbox.left(), bbox.top(), bbox.width(), bbox.height())
    } else {
        let svg_size = tree.size();
        (0.0, 0.0, svg_size.width().max(1.0), svg_size.height().max(1.0))
    };

    let max_dim = inner_canvas_extent(size, apply_padding);
    let scale = (max_dim / src_w).min(max_dim / src_h);
    let tx = (size as f32 - src_w * scale) / 2.0 - origin_x * scale;
    let ty = (size as f32 - src_h * scale) / 2.0 - origin_y * scale;

    let mut pixmap =
        Pixmap::new(size, size).ok_or_else(|| "Falha ao alocar buffer SVG".to_string())?;
    let transform = Transform::from_scale(scale, scale).post_translate(tx, ty);
    resvg::render(&tree, transform, &mut pixmap.as_mut());

    // tiny-skia outputs premultiplied RGBA; un-premultiply so `.ico` edges avoid dark halos.
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for px in pixmap.data().chunks_exact(4) {
        let a = px[3];
        if a == 0 {
            rgba.extend_from_slice(&[0, 0, 0, 0]);
        } else if a == 255 {
            rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
        } else {
            let af = a as f32;
            let r = ((px[0] as f32 * 255.0) / af).round().clamp(0.0, 255.0) as u8;
            let g = ((px[1] as f32 * 255.0) / af).round().clamp(0.0, 255.0) as u8;
            let b = ((px[2] as f32 * 255.0) / af).round().clamp(0.0, 255.0) as u8;
            rgba.extend_from_slice(&[r, g, b, a]);
        }
    }
    Ok(rgba)
}

/// Generates a multi-layer Windows `.ico` file (256, 64, 48, 32, 24, 16 px, 32-bit RGBA).
pub fn generate_ico_from_file(
    source: &Path,
    output_ico: &Path,
    apply_padding: bool,
) -> Result<usize, String> {
    if let Some(parent) = output_ico.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("Falha ao criar pasta '{}': {err}", parent.display()))?;
    }

    let mut icon_dir = IconDir::new(ResourceType::Icon);
    for &size in WINDOWS_ICO_SIZES {
        let rgba = render_rgba_square(source, size, apply_padding)?;
        let image = IconImage::from_rgba_data(size, size, rgba);
        let entry = IconDirEntry::encode(&image)
            .map_err(|err| format!("Falha ao codificar camada {size}px: {err}"))?;
        icon_dir.add_entry(entry);
    }

    let tmp_path = output_ico.with_extension("ico.tmp");
    {
        let file = File::create(&tmp_path)
            .map_err(|err| format!("Falha ao criar '{}': {err}", tmp_path.display()))?;
        let writer = BufWriter::new(file);
        icon_dir
            .write(writer)
            .map_err(|err| format!("Falha ao gravar .ico: {err}"))?;
    }

    if output_ico.exists() {
        fs::remove_file(output_ico)
            .map_err(|err| format!("Falha ao substituir '{}': {err}", output_ico.display()))?;
    }
    fs::rename(&tmp_path, output_ico)
        .map_err(|err| format!("Falha ao finalizar '{}': {err}", output_ico.display()))?;

    Ok(WINDOWS_ICO_SIZES.len())
}

/// Renders a checkerboard-composited BGRA32 preview buffer suitable for Win32 `StretchDIBits`.
pub fn render_preview_bgra(
    source: &Path,
    size: u32,
    apply_padding: bool,
    dark_mode: bool,
) -> Result<Vec<u8>, String> {
    let rgba = render_rgba_square(source, size, apply_padding)?;
    let cell = (size / 12).max(6);
    let (c_a, c_b) = if dark_mode { (46u8, 60u8) } else { (222u8, 240u8) };
    let mut bgra = Vec::with_capacity(rgba.len());

    for y in 0..size {
        for x in 0..size {
            let idx = ((y * size + x) * 4) as usize;
            let checker = if ((x / cell) + (y / cell)) % 2 == 0 {
                c_a
            } else {
                c_b
            } as f32;
            let alpha = rgba[idx + 3] as f32 / 255.0;
            let inv = 1.0 - alpha;
            let r = (rgba[idx] as f32 * alpha + checker * inv).round().clamp(0.0, 255.0) as u8;
            let g = (rgba[idx + 1] as f32 * alpha + checker * inv).round().clamp(0.0, 255.0) as u8;
            let b = (rgba[idx + 2] as f32 * alpha + checker * inv).round().clamp(0.0, 255.0) as u8;
            bgra.extend_from_slice(&[b, g, r, 255]);
        }
    }
    Ok(bgra)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("bockbar_ico_{label}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn generates_6_size_ico_from_png_with_padding() {
        let dir = test_temp_dir("png");
        let src = dir.join("solid.png");
        let out = dir.join("solid.ico");

        let img = RgbaImage::from_pixel(128, 128, image::Rgba([0, 120, 212, 255]));
        img.save(&src).expect("save png");

        let count = generate_ico_from_file(&src, &out, true).expect("generate ico from png");
        assert_eq!(count, 6);

        let reader = File::open(&out).expect("open ico");
        let parsed = IconDir::read(reader).expect("read ico");
        let widths: Vec<u32> = parsed.entries().iter().map(|e| e.width()).collect();
        assert_eq!(widths, vec![256, 64, 48, 32, 24, 16]);

        let large = parsed.entries()[0].decode().expect("decode 256px");
        let data = large.rgba_data();
        // Corner pixel must remain transparent thanks to 10% padding.
        assert_eq!(data[3], 0);
        // Center pixel must stay opaque.
        let center_alpha = data[((128 * 256 + 128) * 4) + 3];
        assert_eq!(center_alpha, 255);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn generates_6_size_ico_from_svg_with_clean_alpha() {
        let dir = test_temp_dir("svg");
        let src = dir.join("circle.svg");
        let out = dir.join("circle.ico");
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><circle cx="50" cy="50" r="48" fill="#0078D4"/></svg>"##;
        fs::write(&src, svg).expect("write svg");

        let count = generate_ico_from_file(&src, &out, true).expect("generate ico from svg");
        assert_eq!(count, 6);

        let reader = File::open(&out).expect("open ico");
        let parsed = IconDir::read(reader).expect("read ico");
        let widths: Vec<u32> = parsed.entries().iter().map(|e| e.width()).collect();
        assert_eq!(widths, vec![256, 64, 48, 32, 24, 16]);

        let large = parsed.entries()[0].decode().expect("decode 256px");
        let data = large.rgba_data();
        assert_eq!(data[3], 0);
        let center_alpha = data[((128 * 256 + 128) * 4) + 3];
        assert_eq!(center_alpha, 255);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn auto_trims_empty_png_margins_to_fill_canvas() {
        let dir = test_temp_dir("autotrim");
        let src = dir.join("padded.png");
        let out = dir.join("trimmed.ico");

        let mut img = RgbaImage::new(200, 200);
        let inner = RgbaImage::from_pixel(100, 100, image::Rgba([0, 120, 212, 255]));
        overlay(&mut img, &inner, 50, 50);
        img.save(&src).expect("save padded png");

        let count = generate_ico_from_file(&src, &out, false).expect("generate trimmed ico");
        assert_eq!(count, 6);

        let reader = File::open(&out).expect("open ico");
        let parsed = IconDir::read(reader).expect("read ico");
        let large = parsed.entries()[0].decode().expect("decode 256px");
        let data = large.rgba_data();
        // Edge midpoint must now be opaque because the 50px transparent margin was trimmed away.
        let edge_alpha = data[((128 * 256 + 4) * 4) + 3];
        assert_eq!(edge_alpha, 255);

        let _ = fs::remove_dir_all(&dir);
    }
}
