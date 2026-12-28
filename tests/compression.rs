use std::{
    fs,
    io::Cursor,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

use image::{DynamicImage, ImageFormat, RgbImage, codecs::jpeg::JpegEncoder};
use image_compressor::compression::{CompressionError, compress_batch, compress_file};

static NEXT_DIRECTORY: AtomicUsize = AtomicUsize::new(0);
const PIXELS: [u8; 12] = [255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255];

fn temp_dir() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "image-compressor-{}-{}",
        std::process::id(),
        NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&path).unwrap();
    path
}

fn write_image(directory: &Path, name: &str, format: ImageFormat) -> PathBuf {
    let path = directory.join(name);
    if format == ImageFormat::WebP {
        let bytes = webp::Encoder::from_rgb(&PIXELS, 2, 2).encode(80.0);
        fs::write(&path, &*bytes).unwrap();
    } else {
        let image = DynamicImage::ImageRgb8(RgbImage::from_raw(2, 2, PIXELS.to_vec()).unwrap());
        let mut encoded = Cursor::new(Vec::new());
        image.write_to(&mut encoded, format).unwrap();
        fs::write(&path, encoded.into_inner()).unwrap();
    }
    path
}

fn write_low_quality_noisy_jpeg(directory: &Path) -> PathBuf {
    let mut state = 0x1234_5678u32;
    let pixels: Vec<u8> = (0..256 * 256 * 3)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 24) as u8
        })
        .collect();
    let image = RgbImage::from_raw(256, 256, pixels).unwrap();
    let path = directory.join("low-quality.jpg");
    let mut encoded = Cursor::new(Vec::new());
    JpegEncoder::new_with_quality(&mut encoded, 5)
        .encode_image(&image)
        .unwrap();
    fs::write(&path, encoded.into_inner()).unwrap();
    path
}

#[test]
fn png_compression_preserves_input_and_reports_sizes() {
    let root = temp_dir();
    let inputs = root.join("inputs");
    let outputs = root.join("outputs");
    fs::create_dir(&inputs).unwrap();
    fs::create_dir(&outputs).unwrap();
    let input = write_image(&inputs, "photo.png", ImageFormat::Png);
    let original = fs::read(&input).unwrap();

    let result = compress_file(&input, &outputs, 100).unwrap();

    assert_eq!(fs::read(&input).unwrap(), original);
    assert_eq!(result.input_bytes, original.len() as u64);
    assert_eq!(
        result.output_bytes,
        fs::metadata(&result.output_path).unwrap().len()
    );
    assert_eq!(
        result.output_path.file_name().unwrap(),
        "photo_compressed.png"
    );
    assert_eq!(
        image::ImageFormat::from_path(&result.output_path).unwrap(),
        ImageFormat::Png
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn jpeg_and_webp_compress_to_their_original_formats() {
    let root = temp_dir();
    let outputs = root.join("outputs");
    fs::create_dir(&outputs).unwrap();

    for (name, format) in [
        ("photo.jpg", ImageFormat::Jpeg),
        ("photo.webp", ImageFormat::WebP),
    ] {
        let input = write_image(&root, name, format);
        let result = compress_file(&input, &outputs, 80).unwrap();
        assert_eq!(
            image::ImageFormat::from_path(&result.output_path).unwrap(),
            format
        );
        assert_eq!(image::open(&result.output_path).unwrap().width(), 2);
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn lossy_formats_reject_quality_outside_one_to_one_hundred() {
    let root = temp_dir();
    let outputs = root.join("outputs");
    fs::create_dir(&outputs).unwrap();
    let input = write_image(&root, "photo.jpg", ImageFormat::Jpeg);

    for quality in [0, 101] {
        assert!(matches!(
            compress_file(&input, &outputs, quality),
            Err(CompressionError::InvalidQuality(_))
        ));
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn unsupported_extensions_are_rejected() {
    let root = temp_dir();
    let outputs = root.join("outputs");
    fs::create_dir(&outputs).unwrap();
    let input = root.join("photo.gif");
    fs::write(&input, b"not supported").unwrap();

    assert!(matches!(
        compress_file(&input, &outputs, 80),
        Err(CompressionError::UnsupportedFormat(_))
    ));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn existing_output_is_not_overwritten() {
    let root = temp_dir();
    let outputs = root.join("outputs");
    fs::create_dir(&outputs).unwrap();
    let input = write_image(&root, "photo.png", ImageFormat::Png);
    let existing = outputs.join("photo_compressed.png");
    fs::write(&existing, b"keep").unwrap();

    let result = compress_file(&input, &outputs, 80).unwrap();

    assert_eq!(fs::read(existing).unwrap(), b"keep");
    assert_eq!(
        result.output_path.file_name().unwrap(),
        "photo_compressed_1.png"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn batch_continues_after_an_invalid_image() {
    let root = temp_dir();
    let outputs = root.join("outputs");
    fs::create_dir(&outputs).unwrap();
    let invalid = root.join("broken.png");
    fs::write(&invalid, b"not an image").unwrap();
    let valid = write_image(&root, "valid.png", ImageFormat::Png);

    let results = compress_batch(&[invalid, valid], &outputs, 80);

    assert!(results[0].is_err());
    assert!(results[1].is_ok());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn recompression_never_grows_an_already_compressed_jpeg() {
    let root = temp_dir();
    let outputs = root.join("outputs");
    fs::create_dir(&outputs).unwrap();
    let input = write_low_quality_noisy_jpeg(&root);
    let original = fs::read(&input).unwrap();

    let result = compress_file(&input, &outputs, 80).unwrap();

    assert_eq!(result.output_bytes, result.input_bytes);
    assert_eq!(fs::read(result.output_path).unwrap(), original);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn png_lossless_reduces_unoptimized_rgba_and_preserves_pixels() {
    let root = temp_dir();
    let outputs = root.join("outputs");
    fs::create_dir(&outputs).unwrap();

    let mut rgba = image::RgbaImage::from_pixel(128, 128, image::Rgba([240, 244, 248, 255]));
    for y in 0..32 {
        for x in 0..128 {
            rgba.put_pixel(x, y, image::Rgba([30, 41, 59, 255]));
        }
    }
    let input = root.join("ui.png");
    rgba.save(&input).unwrap();

    let first = compress_file(&input, &outputs, 100).unwrap();
    assert!(
        first.output_bytes < first.input_bytes,
        "expected reduction: {} -> {}",
        first.input_bytes,
        first.output_bytes
    );
    assert_eq!(image::open(&first.output_path).unwrap().to_rgba8(), rgba);

    let already_optimized = fs::read(&first.output_path).unwrap();
    let second = compress_file(&first.output_path, &outputs, 100).unwrap();
    assert_eq!(second.output_bytes, second.input_bytes);
    assert_eq!(fs::read(&second.output_path).unwrap(), already_optimized);

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn png_lossy_reduces_truecolor_and_preserves_transparency() {
    let root = temp_dir();
    let outputs = root.join("outputs");
    fs::create_dir(&outputs).unwrap();

    let mut rgba = image::RgbaImage::new(128, 128);
    for y in 0..128u32 {
        for x in 0..128u32 {
            let alpha = if y < 16 {
                0
            } else if y < 32 {
                128
            } else {
                255
            };
            rgba.put_pixel(
                x,
                y,
                image::Rgba([(x * 2) as u8, (y * 2) as u8, ((x + y) % 256) as u8, alpha]),
            );
        }
    }
    let input = root.join("gradient_alpha.png");
    rgba.save(&input).unwrap();

    let result = compress_file(&input, &outputs, 80).unwrap();
    assert!(
        result.output_bytes < result.input_bytes,
        "expected lossy reduction: {} -> {}",
        result.input_bytes,
        result.output_bytes
    );

    let decoded = image::open(&result.output_path).unwrap().to_rgba8();
    assert_eq!(decoded.dimensions(), (128, 128));
    assert_eq!(decoded.get_pixel(64, 4)[3], 0);
    assert!(decoded.get_pixel(64, 24)[3] > 0 && decoded.get_pixel(64, 24)[3] < 255);
    assert_eq!(decoded.get_pixel(64, 64)[3], 255);

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn perceptual_dssim_and_binary_search_select_acceptable_candidate() {
    use image_compressor::compression::{perceptual_dssim, search_by_dssim};

    let mut original = image::RgbaImage::new(64, 64);
    for y in 0..64u32 {
        for x in 0..64u32 {
            original.put_pixel(x, y, image::Rgba([(x * 4) as u8, (y * 4) as u8, 128, 255]));
        }
    }

    let identical = perceptual_dssim(&original, &original).unwrap();
    assert!(identical < 1e-6, "expected ~0.0, got {identical}");

    let degraded = image::RgbaImage::from_pixel(64, 64, image::Rgba([0, 0, 0, 255]));
    let diff = perceptual_dssim(&original, &degraded).unwrap();
    assert!(diff > 0.01, "expected degraded dssim > 0.01, got {diff}");

    let found = search_by_dssim(&original, 20, 95, 0.01, |q| {
        let mut buf = Cursor::new(Vec::new());
        let rgb = DynamicImage::ImageRgba8(original.clone()).to_rgb8();
        JpegEncoder::new_with_quality(&mut buf, q as u8)
            .encode_image(&rgb)
            .unwrap();
        Ok(buf.into_inner())
    })
    .unwrap();
    let (chosen_q, bytes, score) = found.expect("expected a candidate within max_dssim");
    assert!((20..=95).contains(&chosen_q));
    assert!(!bytes.is_empty());
    assert!(score <= 0.01);

    let impossible = search_by_dssim(&original, 1, 5, 0.0, |_| {
        let mut buf = Cursor::new(Vec::new());
        DynamicImage::ImageRgba8(degraded.clone())
            .write_to(&mut buf, ImageFormat::Png)
            .unwrap();
        Ok(buf.into_inner())
    })
    .unwrap();
    assert!(impossible.is_none());
}

#[test]
fn max_profile_compresses_without_growing() {
    use image_compressor::compression::{CompressionProfile, compress_file_with_profile};

    let root = temp_dir();
    let outputs = root.join("outputs");
    fs::create_dir(&outputs).unwrap();

    let mut rgba = image::RgbaImage::new(64, 64);
    for y in 0..64u32 {
        for x in 0..64u32 {
            rgba.put_pixel(x, y, image::Rgba([(x * 4) as u8, (y * 4) as u8, 128, 255]));
        }
    }
    let input = root.join("grad.png");
    rgba.save(&input).unwrap();

    let result = compress_file_with_profile(&input, &outputs, 80, CompressionProfile::Max).unwrap();
    assert!(result.output_bytes <= result.input_bytes);
    assert_eq!(image::open(&result.output_path).unwrap().width(), 64);

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn format_mismatch_between_extension_and_magic_bytes_is_rejected() {
    let root = temp_dir();
    let outputs = root.join("outputs");
    fs::create_dir(&outputs).unwrap();

    let png_path = write_image(&root, "real.png", ImageFormat::Png);
    let spoofed_jpg = root.join("spoofed.jpg");
    fs::copy(&png_path, &spoofed_jpg).unwrap();

    assert!(matches!(
        compress_file(&spoofed_jpg, &outputs, 80),
        Err(CompressionError::FormatMismatch {
            expected: "JPEG",
            ..
        })
    ));

    fs::remove_dir_all(root).unwrap();
}
