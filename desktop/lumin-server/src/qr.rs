//! 二维码 PNG 生成（Web 端 `/api/system/qr` 与桌面端共用）。

use std::io::Cursor;

const MAX_URL_LENGTH: usize = 2000;

/// 生成二维码 PNG 字节。内容超长或编码失败时返回中文错误。
pub fn png_bytes(url: &str) -> Result<Vec<u8>, String> {
    if url.len() > MAX_URL_LENGTH {
        return Err("二维码内容过长".to_string());
    }

    let code = qrcode::QrCode::with_error_correction_level(url.as_bytes(), qrcode::EcLevel::Q)
        .map_err(|_| "无法生成二维码".to_string())?;

    let image = code
        .render::<image::Luma<u8>>()
        .min_dimensions(256, 256)
        .build();
    let mut buffer = Cursor::new(Vec::new());
    image
        .write_to(&mut buffer, image::ImageFormat::Png)
        .map_err(|_| "二维码编码失败".to_string())?;
    Ok(buffer.into_inner())
}

/// 生成 `data:image/png;base64,...`，供 Tauri 命令直接交给 `<img>`。
pub fn data_url(url: &str) -> Result<String, String> {
    use base64::Engine as _;
    let png = png_bytes(url)?;
    Ok(format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(png)
    ))
}
