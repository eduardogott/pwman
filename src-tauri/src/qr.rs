//! QR code reading (for 2FA setup codes) from images, the clipboard and the screen.

use pwman_core::tr;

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
        .as_chunks::<4>()
        .0
        .iter()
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

/// A QR code as rows of dark (`true`) and light modules, without the quiet zone.
#[derive(serde::Serialize)]
pub struct QrMatrix {
    pub size: usize,
    /// `size * size` characters, row by row: '1' = dark.
    pub modules: String,
}

pub fn encode(text: &str) -> Result<QrMatrix, String> {
    let code = qrcode::QrCode::with_error_correction_level(text.as_bytes(), qrcode::EcLevel::M)
        .map_err(|e| tr!("Couldn't make a QR code: {error}", error = e))?;
    let modules = code.to_colors().iter().map(|c| if *c == qrcode::Color::Dark { '1' } else { '0' }).collect();
    Ok(QrMatrix { size: code.width(), modules })
}

/// Escape a value for the `WIFI:` QR format.
fn wifi_escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        if matches!(c, '\\' | ';' | ',' | ':' | '"') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// The text phone cameras read to join a Wi-Fi network: `WIFI:T:WPA;S:name;P:password;;`.
pub fn wifi_join_text(ssid: &str, password: &str, security: &str, hidden: bool) -> String {
    let security = security.trim().to_uppercase();
    let kind = if security == "OPEN" || security == "NONE" || password.is_empty() {
        "nopass"
    } else if security == "WEP" {
        "WEP"
    } else {
        "WPA"
    };
    let mut text = format!("WIFI:T:{kind};S:{};", wifi_escape(ssid));
    if kind != "nopass" {
        text.push_str(&format!("P:{};", wifi_escape(password)));
    }
    if hidden {
        text.push_str("H:true;");
    }
    text.push(';');
    text
}

pub fn decode_image_bytes(bytes: &[u8]) -> Result<Vec<String>, String> {
    let img = image::load_from_memory(bytes).map_err(|e| tr!("Couldn't read the image: {error}", error = e))?;
    let rgba = img.to_rgba8();
    Ok(decode_pixels(rgba.width() as usize, rgba.height() as usize, rgba.as_raw(), false))
}

pub fn decode_image_file(path: &std::path::Path) -> Result<Vec<String>, String> {
    let bytes =
        std::fs::read(path).map_err(|e| tr!("Couldn't open {file}: {error}", file = path.display(), error = e))?;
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

    #[test]
    fn wifi_join_codes() {
        assert_eq!(wifi_join_text("Home", "pa;ss", "WPA2/WPA3", false), "WIFI:T:WPA;S:Home;P:pa\\;ss;;");
        assert_eq!(wifi_join_text("Cafe", "", "Open", true), "WIFI:T:nopass;S:Cafe;H:true;;");
        assert_eq!(wifi_join_text("Old", "x", "WEP", false), "WIFI:T:WEP;S:Old;P:x;;");
    }

    #[test]
    fn encoded_codes_can_be_read_back() {
        let text = wifi_join_text("My \"Net\"", "correct horse battery staple", "WPA2", false);
        let qr = encode(&text).unwrap();
        assert_eq!(qr.modules.len(), qr.size * qr.size);
        // Render with a quiet zone, 4 pixels per module, and decode it again.
        let (scale, quiet) = (4, 4);
        let side = (qr.size + 2 * quiet) * scale;
        let mut luma = vec![255u8; side * side];
        for (i, c) in qr.modules.chars().enumerate() {
            if c == '1' {
                let (mx, my) = (i % qr.size + quiet, i / qr.size + quiet);
                for y in my * scale..(my + 1) * scale {
                    luma[y * side + mx * scale..y * side + (mx + 1) * scale].fill(0);
                }
            }
        }
        assert_eq!(decode_luma(side, side, &luma), [text]);
    }
}
