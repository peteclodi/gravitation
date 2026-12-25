//! PNG screenshot encoding and optional `wgpu` framebuffer readback.

use image::codecs::png::PngEncoder;
use image::{ExtendedColorType, ImageEncoder};

/// Required row alignment in bytes for `wgpu` texture-to-buffer copies.
pub const WGPU_COPY_BYTES_PER_ROW_ALIGNMENT: u32 = 256;

/// Encodes a tightly packed `RGBA8` pixel buffer into PNG bytes.
///
/// Validates non-zero dimensions and exact buffer length (`width * height * 4`).
pub fn encode_rgba_to_png(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    if width == 0 || height == 0 {
        return Err(format!(
            "invalid screenshot dimensions: {width}x{height} (must be non-zero)"
        ));
    }
    let expected_len = usize::try_from(width)
        .ok()
        .and_then(|w| usize::try_from(height).ok().and_then(|h| w.checked_mul(h)))
        .and_then(|px| px.checked_mul(4))
        .ok_or_else(|| format!("screenshot dimensions overflow buffer size: {width}x{height}"))?;

    if rgba.len() != expected_len {
        return Err(format!(
            "RGBA buffer length mismatch: expected {expected_len} bytes for {width}x{height}, got {}",
            rgba.len()
        ));
    }

    let mut png_bytes = Vec::new();
    let encoder = PngEncoder::new(&mut png_bytes);
    encoder
        .write_image(rgba, width, height, ExtendedColorType::Rgba8)
        .map_err(|err| format!("PNG encoding failed: {err}"))?;
    Ok(png_bytes)
}

/// Aligns an unpadded row byte width up to `wgpu`'s 256-byte row alignment boundary.
pub const fn align_bytes_per_row(unpadded_bytes_per_row: u32) -> u32 {
    let align = WGPU_COPY_BYTES_PER_ROW_ALIGNMENT;
    unpadded_bytes_per_row.div_ceil(align) * align
}

/// Strips trailing per-row alignment padding from a mapped GPU staging buffer.
pub fn strip_row_padding(
    padded: &[u8],
    width: u32,
    height: u32,
    padded_bytes_per_row: u32,
) -> Result<Vec<u8>, String> {
    if width == 0 || height == 0 {
        return Err(format!(
            "invalid texture dimensions: {width}x{height} (must be non-zero)"
        ));
    }
    let unpadded_row = usize::try_from(width)
        .ok()
        .and_then(|w| w.checked_mul(4))
        .ok_or_else(|| "texture width overflows row byte count".to_owned())?;
    let padded_row = usize::try_from(padded_bytes_per_row)
        .map_err(|_| "padded row byte count exceeds platform usize".to_owned())?;
    let height_usize =
        usize::try_from(height).map_err(|_| "texture height exceeds platform usize".to_owned())?;

    if padded_row < unpadded_row {
        return Err(format!(
            "padded_bytes_per_row ({padded_row}) is smaller than unpadded row ({unpadded_row})"
        ));
    }
    let required_padded = padded_row
        .checked_mul(height_usize)
        .ok_or_else(|| "padded staging buffer size overflow".to_owned())?;
    if padded.len() < required_padded {
        return Err(format!(
            "mapped buffer too small: expected at least {required_padded} bytes, got {}",
            padded.len()
        ));
    }

    let mut tight = Vec::with_capacity(
        unpadded_row
            .checked_mul(height_usize)
            .ok_or_else(|| "RGBA output buffer size overflow".to_owned())?,
    );
    for row in 0..height_usize {
        let row_start = row * padded_row;
        tight.extend_from_slice(&padded[row_start..row_start + unpadded_row]);
    }
    Ok(tight)
}

/// Swizzles a tightly packed `BGRA8` pixel buffer into `RGBA8` in place.
pub fn bgra_to_rgba_in_place(pixels: &mut [u8]) {
    for chunk in pixels.as_chunks_mut::<4>().0 {
        chunk.swap(0, 2);
    }
}

/// Copies a `wgpu::Texture` (with `TextureUsages::COPY_SRC`) into CPU memory and encodes it as PNG.
///
/// Supports `Rgba8Unorm`, `Rgba8UnormSrgb`, `Bgra8Unorm`, and `Bgra8UnormSrgb` formats.
/// Handles `wgpu::COPY_BYTES_PER_ROW_ALIGNMENT` (256-byte row alignment) and BGRA-to-RGBA swizzling.
#[cfg(feature = "wgpu-capture")]
pub fn copy_texture_to_png(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
) -> Result<Vec<u8>, String> {
    use std::sync::mpsc;
    use std::time::Duration;

    if width == 0 || height == 0 {
        return Err(format!(
            "invalid texture dimensions: {width}x{height} (must be non-zero)"
        ));
    }

    let needs_bgra_swizzle = match format {
        wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Rgba8UnormSrgb => false,
        wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb => true,
        other => {
            return Err(format!(
                "unsupported wgpu texture format for screenshot capture: {other:?}"
            ));
        }
    };

    let unpadded_bytes_per_row = width
        .checked_mul(4)
        .ok_or_else(|| "texture width overflows row byte calculation".to_owned())?;
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let padded_bytes_per_row = unpadded_bytes_per_row
        .checked_add(align - 1)
        .map(|v| (v / align) * align)
        .ok_or_else(|| "padded row byte calculation overflow".to_owned())?;

    let buffer_size = u64::from(padded_bytes_per_row)
        .checked_mul(u64::from(height))
        .ok_or_else(|| "staging buffer size overflow".to_owned())?;

    let staging_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("bug_smasher_screenshot_staging"),
        size: buffer_size,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("bug_smasher_screenshot_encoder"),
    });

    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &staging_buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded_bytes_per_row),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );

    let submission_index = queue.submit(std::iter::once(encoder.finish()));

    let slice = staging_buffer.slice(..);
    let (tx, rx) = mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |res| {
        let _ = tx.send(res);
    });

    let _ = device.poll(wgpu::PollType::Wait {
        submission_index: Some(submission_index),
        timeout: Some(Duration::from_secs(5)),
    });

    let map_result = rx
        .recv_timeout(Duration::from_secs(5))
        .map_err(|err| format!("timed out waiting for wgpu buffer map: {err}"))?;
    map_result.map_err(|err| format!("failed to map wgpu staging buffer: {err}"))?;

    let mapped = slice
        .get_mapped_range()
        .map_err(|err| format!("failed to read mapped wgpu staging buffer: {err}"))?;
    let mut rgba = strip_row_padding(&mapped, width, height, padded_bytes_per_row)?;
    drop(mapped);
    staging_buffer.unmap();

    if needs_bgra_swizzle {
        bgra_to_rgba_in_place(&mut rgba);
    }

    encode_rgba_to_png(width, height, &rgba)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG_MAGIC: [u8; 8] = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];

    #[test]
    fn encodes_valid_rgba_buffer_to_png_with_magic_header() {
        let rgba: Vec<u8> = vec![
            255, 0, 0, 255, // red
            0, 255, 0, 255, // green
            0, 0, 255, 255, // blue
            255, 255, 0, 255, // yellow
        ];
        let png = encode_rgba_to_png(2, 2, &rgba).unwrap();
        assert!(png.len() > PNG_MAGIC.len());
        assert_eq!(&png[..8], &PNG_MAGIC);
    }

    #[test]
    fn rejects_invalid_dimensions_or_mismatched_buffer() {
        assert!(encode_rgba_to_png(0, 2, &[]).is_err());
        assert!(encode_rgba_to_png(2, 2, &[0u8; 8]).is_err());
    }

    #[test]
    fn strips_row_padding_and_swizzles_bgra_to_rgba() {
        let padded_row = align_bytes_per_row(8);
        assert_eq!(padded_row, 256);

        let mut padded = vec![0u8; 512];
        // Row 0: 2 BGRA pixels
        padded[0..8].copy_from_slice(&[10, 20, 30, 255, 40, 50, 60, 255]);
        // Row 1: 2 BGRA pixels
        padded[256..264].copy_from_slice(&[70, 80, 90, 255, 100, 110, 120, 255]);

        let mut pixels = strip_row_padding(&padded, 2, 2, padded_row).unwrap();
        bgra_to_rgba_in_place(&mut pixels);

        assert_eq!(
            pixels,
            vec![
                30, 20, 10, 255, 60, 50, 40, 255, 90, 80, 70, 255, 120, 110, 100, 255
            ]
        );
    }
}
