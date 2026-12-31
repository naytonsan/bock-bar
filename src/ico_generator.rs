use crate::portable_storage::sanitize_filename;
use ico::{IconDir, IconDirEntry, IconImage, ResourceType};
use image::imageops::{overlay, resize, FilterType};
use image::RgbaImage;
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Options, Tree};
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::{Path, PathBuf};

/// Standard multi-size Windows 11 icon layers (256px is PNG-compressed inside `.ico`).
pub const WINDOWS_ICO_SIZES: &[u32] = &[256, 64, 48, 32, 24, 16];
/// Recommended transparent breathing margin on each side (~10%).
pub const DEFAULT_PADDING_RATIO: f32 = 0.10;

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

fn render_png_square(source: &Path, size: u32, apply_padding: bool) -> Result<Vec<u8>, String> {
    let loaded = image::open(source)
        .map_err(|err| format!("Falha ao abrir PNG '{}': {err}", source.display()))?
        .to_rgba8();

    let src_w = loaded.width().max(1) as f32;
    let src_h = loaded.height().max(1) as f32;
    let max_dim = inner_canvas_extent(size, apply_padding);
    let scale = (max_dim / src_w).min(max_dim / src_h);
    let dst_w = (src_w * scale).round().clamp(1.0, size as f32) as u32;
    let dst_h = (src_h * scale).round().clamp(1.0, size as f32) as u32;

    let resized = resize(&loaded, dst_w, dst_h, FilterType::Lanczos3);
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

    let svg_size = tree.size();
    let src_w = svg_size.width().max(1.0);
    let src_h = svg_size.height().max(1.0);
    let max_dim = inner_canvas_extent(size, apply_padding);
    let scale = (max_dim / src_w).min(max_dim / src_h);
    let tx = (size as f32 - src_w * scale) / 2.0;
    let ty = (size as f32 - src_h * scale) / 2.0;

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
}
