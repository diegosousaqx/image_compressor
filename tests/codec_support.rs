use std::io::Cursor;

use image::{DynamicImage, ImageFormat, RgbImage};

const PIXELS: [u8; 12] = [255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255];

fn image_round_trip(format: ImageFormat) {
    let image = DynamicImage::ImageRgb8(RgbImage::from_raw(2, 2, PIXELS.to_vec()).unwrap());
    let mut encoded = Cursor::new(Vec::new());

    image.write_to(&mut encoded, format).unwrap();

    let decoded = image::load_from_memory_with_format(encoded.get_ref(), format).unwrap();
    assert_eq!((decoded.width(), decoded.height()), (2, 2));
}

#[test]
fn png_and_jpeg_codecs_round_trip() {
    image_round_trip(ImageFormat::Png);
    image_round_trip(ImageFormat::Jpeg);
}

#[test]
fn lossy_webp_output_decodes() {
    let bytes = webp::Encoder::from_rgb(&PIXELS, 2, 2).encode(80.0);
    let decoded = image::load_from_memory_with_format(&bytes, ImageFormat::WebP).unwrap();

    assert_eq!((decoded.width(), decoded.height()), (2, 2));
}
