//! QR codes drawn on this computer, so the big screen needs no network.

use qrcode::{render::svg, QrCode};

pub fn svg(text: &str) -> Result<String, String> {
    let code = QrCode::new(text.as_bytes()).map_err(|e| e.to_string())?;
    Ok(code.render::<svg::Color>().min_dimensions(400, 400).build())
}
