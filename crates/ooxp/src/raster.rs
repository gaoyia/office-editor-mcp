//! 各平台共用的栅格解码。
//! PNG 用 `png` 箱，展开索引色、灰度和 tRNS，16 位降到 8 位，保留直通 alpha。
//! JPEG、GIF（只取第一帧）、BMP、TIFF、WebP 用 `image` 箱，Windows、Linux、macOS 走同一条路径。
//! 边长为 0、超过 4096，或解不开时返回 `None`。EMF / WMF 不是这层的格式。

use std::io::Cursor;

const MAX_PX: u32 = 4096;

pub(crate) fn decode_portable_rgba(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return decode_png_rgba(bytes);
    }
    let format = portable_format(bytes)?;
    decode_image_rgba(bytes, format)
}

pub(crate) fn is_straight_opaque(rgba: &[u8]) -> bool {
    rgba.len().is_multiple_of(4) && rgba.chunks_exact(4).all(|px| px[3] == 255)
}

fn portable_format(bytes: &[u8]) -> Option<image::ImageFormat> {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(image::ImageFormat::Jpeg)
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some(image::ImageFormat::Gif)
    } else if bytes.starts_with(b"BM") {
        Some(image::ImageFormat::Bmp)
    } else if looks_like_tiff(bytes) {
        Some(image::ImageFormat::Tiff)
    } else if bytes.len() >= 12 && bytes.starts_with(b"RIFF") && bytes[8..12] == *b"WEBP" {
        Some(image::ImageFormat::WebP)
    } else {
        None
    }
}

fn looks_like_tiff(bytes: &[u8]) -> bool {
    bytes.len() >= 8
        && (bytes.starts_with(b"II*\0")
            || bytes.starts_with(b"MM\0*")
            || bytes.starts_with(b"II+\0")
            || bytes.starts_with(b"MM\0+"))
}

fn decode_image_rgba(bytes: &[u8], format: image::ImageFormat) -> Option<(u32, u32, Vec<u8>)> {
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_PX);
    limits.max_image_height = Some(MAX_PX);
    // 4 字节一像素，再留一点解码开销。超过就拒绝，不把大图整张解进内存。
    limits.max_alloc = Some(u64::from(MAX_PX) * u64::from(MAX_PX) * 8);
    let mut reader = image::ImageReader::with_format(Cursor::new(bytes), format);
    reader.limits(limits);
    let image = reader.decode().ok()?;
    let rgba = image.into_rgba8();
    let (w, h) = rgba.dimensions();
    if w == 0 || h == 0 || w > MAX_PX || h > MAX_PX {
        return None;
    }
    let raw = rgba.into_raw();
    if raw.len() != (w as usize) * (h as usize) * 4 {
        return None;
    }
    Some((w, h, raw))
}

fn decode_png_rgba(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    // insertOle / insertInk 预览图的 IDAT CRC 差 4，Office 仍能画。
    decoder.ignore_checksums(true);
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let frame = reader.next_frame(&mut buf).ok()?;
    if frame.width == 0 || frame.height == 0 || frame.width > MAX_PX || frame.height > MAX_PX {
        return None;
    }
    let raw = &buf[..frame.buffer_size()];
    let rgba = match frame.color_type {
        png::ColorType::Rgba => raw.to_vec(),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity(raw.len() / 3 * 4);
            for chunk in raw.as_chunks::<3>().0 {
                out.extend_from_slice(&[chunk[0], chunk[1], chunk[2], 255]);
            }
            out
        }
        // `EXPAND` 不把 8 位灰度升成 RGB，这里补上。
        png::ColorType::Grayscale => {
            let mut out = Vec::with_capacity(raw.len() * 4);
            for gray in raw {
                out.extend_from_slice(&[*gray, *gray, *gray, 255]);
            }
            out
        }
        png::ColorType::GrayscaleAlpha => {
            let mut out = Vec::with_capacity(raw.len() / 2 * 4);
            for chunk in raw.as_chunks::<2>().0 {
                out.extend_from_slice(&[chunk[0], chunk[0], chunk[0], chunk[1]]);
            }
            out
        }
        _ => return None,
    };
    if rgba.len() != (frame.width as usize) * (frame.height as usize) * 4 {
        return None;
    }
    Some((frame.width, frame.height, rgba))
}
