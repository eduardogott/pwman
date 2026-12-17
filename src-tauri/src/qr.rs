//! QR code reading (for 2FA setup codes) from images, the clipboard and the screen.

/// Decode every QR code in a greyscale image.
fn decode_luma(width: usize, height: usize, luma: &[u8]) -> Vec<String> {
    if width == 0 || height == 0 || luma.len() < width * height {
        return Vec::new();
    }
    let mut prepared = rqrr::PreparedImage::prepare_from_greyscale(width, height, |x, y| luma[y * width + x]);
    prepared.detect_grids().into_iter().filter_map(|g| g.decode().ok().map(|(_, content)| content)).collect()
}

/// Downscale by an integer factor (box filter).
fn downscale(width: usize, height: usize, luma: &[u8], factor: usize) -> (usize, usize, Vec<u8>) {
    let (w, h) = (width / factor, height / factor);
    let mut out = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let mut sum = 0u32;
            for dy in 0..factor {
                let row = (y * factor + dy) * width;
                for dx in 0..factor {
                    sum += u32::from(luma[row + x * factor + dx]);
                }
            }
            out.push((sum / (factor * factor) as u32) as u8);
        }
    }
    (w, h, out)
}

/// Decode QR codes in an RGBA (or BGRA when `bgra`) pixel buffer.
pub fn decode_pixels(width: usize, height: usize, pixels: &[u8], bgra: bool) -> Vec<String> {
    if pixels.len() < width * height * 4 {
        return Vec::new();
    }
    let (ri, bi) = if bgra { (2, 0) } else { (0, 2) };
    let luma: Vec<u8> = pixels
        .chunks_exact(4)
        .map(|p| {
            let (r, g, b, a) = (u32::from(p[ri]), u32::from(p[1]), u32::from(p[bi]), u32::from(p[3]));
            let y = (r * 299 + g * 587 + b * 114) / 1000;
            // Transparent pixels (e.g. PNG snips) count as white.
            ((y * a + 255 * (255 - a)) / 255) as u8
        })
        .collect();
    let found = decode_luma(width, height, &luma);
    if !found.is_empty() || width.max(height) < 2000 {
        return found;
    }
    // Very large screenshots: try again at a lower resolution.
    let (w, h, small) = downscale(width, height, &luma, 2);
    decode_luma(w, h, &small)
}

pub fn decode_image_bytes(bytes: &[u8]) -> Result<Vec<String>, String> {
    let img = image::load_from_memory(bytes).map_err(|e| format!("Couldn't read the image: {e}"))?;
    let rgba = img.to_rgba8();
    Ok(decode_pixels(rgba.width() as usize, rgba.height() as usize, rgba.as_raw(), false))
}

pub fn decode_image_file(path: &std::path::Path) -> Result<Vec<String>, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("Couldn't open {}: {e}", path.display()))?;
    decode_image_bytes(&bytes)
}

pub const SELFTEST_QR: &[u8] = include_bytes!("../assets/selftest-qr.png");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_png() {
        let found = decode_image_bytes(SELFTEST_QR).unwrap();
        assert_eq!(found, ["otpauth://totp/PwMan:self-test?secret=JBSWY3DPEHPK3PXP&issuer=PwMan"]);
    }

    #[test]
    fn decodes_bgra_with_border() {
        let img = image::load_from_memory(SELFTEST_QR).unwrap().to_rgba8();
        let (w, h) = (img.width() as usize, img.height() as usize);
        // Paste into a bigger grey "screen" in BGRA order.
        let (sw, sh) = (w + 300, h + 200);
        let mut screen = vec![200u8; sw * sh * 4];
        for y in 0..h {
            for x in 0..w {
                let p = img.get_pixel(x as u32, y as u32).0;
                let o = ((y + 50) * sw + x + 120) * 4;
                screen[o..o + 4].copy_from_slice(&[p[2], p[1], p[0], 255]);
            }
        }
        assert_eq!(decode_pixels(sw, sh, &screen, true).len(), 1);
        assert!(decode_pixels(10, 10, &[255; 400], false).is_empty());
    }
}
