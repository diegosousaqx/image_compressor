use std::{
    error::Error,
    ffi::OsStr,
    fmt,
    fs::{self, File, OpenOptions},
    io::{self, Cursor, Read, Write},
    path::{Path, PathBuf},
};

use image::{DynamicImage, ImageFormat, ImageReader, Limits};

const MAX_INPUT_BYTES: u64 = 100 * 1024 * 1024;
const MAX_IMAGE_DIMENSION: u32 = 16_384;
const MAX_ALLOC_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Debug)]
pub enum CompressionError {
    UnsupportedFormat(PathBuf),
    FormatMismatch {
        expected: &'static str,
        actual: String,
    },
    FileTooLarge {
        bytes: u64,
        max_bytes: u64,
    },
    ImageTooLarge {
        width: u32,
        height: u32,
        max_dimension: u32,
    },
    InvalidQuality(u8),
    MissingFileName,
    TooManyNameCollisions,
    Io(io::Error),
    Image(image::ImageError),
    Png(oxipng::PngError),
    Perceptual(String),
    Webp(String),
    Cleanup {
        path: PathBuf,
        operation: String,
        source: io::Error,
    },
}

impl fmt::Display for CompressionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedFormat(path) => write!(
                formatter,
                "Formato não suportado: {}. Use PNG, JPG ou WebP.",
                path.display()
            ),
            Self::FormatMismatch { expected, actual } => write!(
                formatter,
                "Conteúdo do arquivo ({actual}) não corresponde à extensão esperada ({expected})."
            ),
            Self::FileTooLarge { bytes, max_bytes } => write!(
                formatter,
                "Arquivo muito grande ({bytes} B); limite máximo de {max_bytes} B."
            ),
            Self::ImageTooLarge {
                width,
                height,
                max_dimension,
            } => write!(
                formatter,
                "Dimensões da imagem ({width}×{height}) excedem o limite seguro de {max_dimension}×{max_dimension}."
            ),
            Self::InvalidQuality(quality) => {
                write!(
                    formatter,
                    "Qualidade inválida: {quality}. Use um valor de 1 a 100."
                )
            }
            Self::MissingFileName => write!(formatter, "O arquivo de entrada não tem nome válido."),
            Self::TooManyNameCollisions => {
                write!(
                    formatter,
                    "Não foi possível encontrar um nome de saída disponível."
                )
            }
            Self::Io(error) | Self::Image(image::ImageError::IoError(error)) => {
                write!(formatter, "{error}")
            }
            Self::Image(error) => write!(formatter, "Falha ao ler ou codificar a imagem: {error}"),
            Self::Png(error) => write!(formatter, "Falha ao otimizar PNG: {error}"),
            Self::Perceptual(error) => write!(formatter, "Falha na avaliação perceptual: {error}"),
            Self::Webp(error) => write!(formatter, "Falha ao codificar WebP: {error}"),
            Self::Cleanup {
                path,
                operation,
                source,
            } => write!(
                formatter,
                "{operation}; também não foi possível remover a saída parcial {}: {source}",
                path.display()
            ),
        }
    }
}

impl Error for CompressionError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io(error) | Self::Image(image::ImageError::IoError(error)) => Some(error),
            Self::Image(error) => Some(error),
            Self::Png(error) => Some(error),
            Self::Cleanup { source, .. } => Some(source),
            _ => None,
        }
    }
}

impl From<io::Error> for CompressionError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<image::ImageError> for CompressionError {
    fn from(error: image::ImageError) -> Self {
        Self::Image(error)
    }
}

impl From<oxipng::PngError> for CompressionError {
    fn from(error: oxipng::PngError) -> Self {
        Self::Png(error)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CompressionProfile {
    Fast,
    #[default]
    Balanced,
    Max,
}

#[derive(Debug)]
pub struct CompressionResult {
    pub output_path: PathBuf,
    pub input_bytes: u64,
    pub output_bytes: u64,
}

impl CompressionResult {
    pub fn saved_bytes(&self) -> i128 {
        i128::from(self.input_bytes) - i128::from(self.output_bytes)
    }
}

#[derive(Clone, Copy)]
enum Format {
    Png,
    Jpeg,
    Webp,
}

impl Format {
    fn from_path(path: &Path) -> Result<Self, CompressionError> {
        match path
            .extension()
            .and_then(OsStr::to_str)
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("png") => Ok(Self::Png),
            Some("jpg" | "jpeg") => Ok(Self::Jpeg),
            Some("webp") => Ok(Self::Webp),
            _ => Err(CompressionError::UnsupportedFormat(path.to_path_buf())),
        }
    }

    fn image_format(self) -> ImageFormat {
        match self {
            Self::Png => ImageFormat::Png,
            Self::Jpeg => ImageFormat::Jpeg,
            Self::Webp => ImageFormat::WebP,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Png => "PNG",
            Self::Jpeg => "JPEG",
            Self::Webp => "WebP",
        }
    }
}

fn image_limits() -> Limits {
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_IMAGE_DIMENSION);
    limits.max_image_height = Some(MAX_IMAGE_DIMENSION);
    limits.max_alloc = Some(MAX_ALLOC_BYTES);
    limits
}

fn validate_magic_and_dimensions(bytes: &[u8], expected: Format) -> Result<(), CompressionError> {
    let actual = image::guess_format(bytes)?;
    if actual != expected.image_format() {
        return Err(CompressionError::FormatMismatch {
            expected: expected.label(),
            actual: format!("{actual:?}"),
        });
    }
    let mut reader = ImageReader::with_format(Cursor::new(bytes), actual);
    reader.limits(image_limits());
    let (width, height) = reader.into_dimensions()?;
    if width > MAX_IMAGE_DIMENSION || height > MAX_IMAGE_DIMENSION {
        return Err(CompressionError::ImageTooLarge {
            width,
            height,
            max_dimension: MAX_IMAGE_DIMENSION,
        });
    }
    Ok(())
}

fn decode_bounded(bytes: &[u8], format: Format) -> Result<DynamicImage, CompressionError> {
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format.image_format());
    reader.limits(image_limits());
    reader.decode().map_err(Into::into)
}

pub fn compress_file(
    input: &Path,
    output_directory: &Path,
    quality: u8,
) -> Result<CompressionResult, CompressionError> {
    compress_file_with_profile(
        input,
        output_directory,
        quality,
        CompressionProfile::Balanced,
    )
}

pub fn compress_file_with_profile(
    input: &Path,
    output_directory: &Path,
    quality: u8,
    profile: CompressionProfile,
) -> Result<CompressionResult, CompressionError> {
    let format = Format::from_path(input)?;
    if !(1..=100).contains(&quality) {
        return Err(CompressionError::InvalidQuality(quality));
    }

    let mut original = Vec::new();
    File::open(input)?
        .take(MAX_INPUT_BYTES + 1)
        .read_to_end(&mut original)?;
    let input_bytes = original.len() as u64;
    if input_bytes > MAX_INPUT_BYTES {
        return Err(CompressionError::FileTooLarge {
            bytes: input_bytes,
            max_bytes: MAX_INPUT_BYTES,
        });
    }
    validate_magic_and_dimensions(&original, format)?;

    let optimized = match format {
        Format::Png => {
            if quality == 100 {
                optimize_png(&original, profile)?
            } else if profile == CompressionProfile::Max {
                let rgba = decode_bounded(&original, Format::Png)?.to_rgba8();
                match search_by_dssim(&rgba, 16, 256, 0.008, |colors| {
                    quantize_png(&rgba, colors as i32, profile)
                })? {
                    Some((_, bytes, _)) => bytes,
                    None => optimize_png_lossy(&original, quality, profile)?,
                }
            } else {
                optimize_png_lossy(&original, quality, profile)?
            }
        }
        Format::Jpeg => {
            let image = decode_bounded(&original, Format::Jpeg)?;
            if profile == CompressionProfile::Max && quality < 100 {
                let rgba = image.to_rgba8();
                match search_by_dssim(
                    &rgba,
                    u32::from(quality.min(40)),
                    u32::from(quality),
                    0.008,
                    |q| encode_jpeg(&image, q as u8),
                )? {
                    Some((_, bytes, _)) => bytes,
                    None => encode_jpeg(&image, quality)?,
                }
            } else {
                encode_jpeg(&image, quality)?
            }
        }
        Format::Webp => {
            let image = decode_bounded(&original, Format::Webp)?;
            if profile == CompressionProfile::Max && quality < 100 {
                let rgba = image.to_rgba8();
                match search_by_dssim(
                    &rgba,
                    u32::from(quality.min(40)),
                    u32::from(quality),
                    0.008,
                    |q| Ok(encode_webp(&image, q as u8)),
                )? {
                    Some((_, bytes, _)) => bytes,
                    None => encode_webp(&image, quality),
                }
            } else {
                encode_webp(&image, quality)
            }
        }
    };

    let (output_path, mut output) = reserve_output(input, output_directory)?;
    let bytes = if optimized.len() < original.len() {
        &optimized
    } else {
        &original
    };
    match output.write_all(bytes).and_then(|()| output.flush()) {
        Ok(()) => Ok(CompressionResult {
            output_path,
            input_bytes,
            output_bytes: bytes.len() as u64,
        }),
        Err(error) => {
            drop(output);
            Err(cleanup_partial_output(output_path, error.into()))
        }
    }
}

pub fn compress_batch(
    inputs: &[PathBuf],
    output_directory: &Path,
    quality: u8,
) -> Vec<Result<CompressionResult, CompressionError>> {
    inputs
        .iter()
        .map(|input| compress_file(input, output_directory, quality))
        .collect()
}

fn reserve_output(
    input: &Path,
    output_directory: &Path,
) -> Result<(PathBuf, File), CompressionError> {
    let stem = input.file_stem().ok_or(CompressionError::MissingFileName)?;
    let extension = input
        .extension()
        .ok_or_else(|| CompressionError::UnsupportedFormat(input.to_path_buf()))?;
    let mut suffix = 0u32;

    loop {
        let mut name = stem.to_os_string();
        name.push("_compressed");
        if suffix > 0 {
            name.push(format!("_{suffix}"));
        }
        name.push(".");
        name.push(extension);
        let path = output_directory.join(name);
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => return Ok((path, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                suffix = suffix
                    .checked_add(1)
                    .ok_or(CompressionError::TooManyNameCollisions)?;
            }
            Err(error) => return Err(error.into()),
        }
    }
}

fn png_options(profile: CompressionProfile) -> oxipng::Options {
    let mut options = match profile {
        CompressionProfile::Fast => oxipng::Options::from_preset(1),
        CompressionProfile::Balanced => oxipng::Options::default(),
        CompressionProfile::Max => oxipng::Options::from_preset(4),
    };
    options.optimize_alpha = true;
    options.strip = oxipng::StripChunks::Safe;
    options
}

fn optimize_png(original: &[u8], profile: CompressionProfile) -> Result<Vec<u8>, CompressionError> {
    oxipng::optimize_from_memory(original, &png_options(profile)).map_err(Into::into)
}

fn optimize_png_lossy(
    original: &[u8],
    quality: u8,
    profile: CompressionProfile,
) -> Result<Vec<u8>, CompressionError> {
    let rgba = decode_bounded(original, Format::Png)?.to_rgba8();
    let max_colors = ((u32::from(quality) * 240) / 99 + 16).clamp(16, 256) as i32;
    quantize_png(&rgba, max_colors, profile)
}

fn quantize_png(
    rgba: &image::RgbaImage,
    max_colors: i32,
    profile: CompressionProfile,
) -> Result<Vec<u8>, CompressionError> {
    let (width, height) = rgba.dimensions();

    let image =
        quantizr::Image::new(rgba.as_raw(), width as usize, height as usize).map_err(|error| {
            CompressionError::Png(oxipng::PngError::Other(error.to_string().into()))
        })?;
    let mut options = quantizr::Options::default();
    options.set_max_colors(max_colors).map_err(|error| {
        CompressionError::Png(oxipng::PngError::Other(error.to_string().into()))
    })?;
    let mut result = quantizr::QuantizeResult::quantize(&image, &options);
    result.set_dithering_level(0.5).map_err(|error| {
        CompressionError::Png(oxipng::PngError::Other(error.to_string().into()))
    })?;

    let mut indexed = vec![0u8; (width as usize) * (height as usize)];
    result.remap_image(&image, &mut indexed).map_err(|error| {
        CompressionError::Png(oxipng::PngError::Other(error.to_string().into()))
    })?;

    let palette: Vec<oxipng::RGBA8> = result
        .get_palette()
        .entries
        .iter()
        .map(|entry| oxipng::RGBA8::new(entry.r, entry.g, entry.b, entry.a))
        .collect();

    let raw = oxipng::RawImage::new(
        width,
        height,
        oxipng::ColorType::Indexed { palette },
        oxipng::BitDepth::Eight,
        indexed,
    )?;
    raw.create_optimized_png(&png_options(profile))
        .map_err(Into::into)
}

fn downscale_if_large(img: &image::RgbaImage) -> Option<image::RgbaImage> {
    let (w, h) = img.dimensions();
    if u64::from(w) * u64::from(h) > 1_000_000 {
        let nw = (w / 2).max(1);
        let nh = (h / 2).max(1);
        Some(image::imageops::resize(
            img,
            nw,
            nh,
            image::imageops::FilterType::Triangle,
        ))
    } else {
        None
    }
}

fn to_dssim_rgba(img: &image::RgbaImage) -> Vec<oxipng::RGBA8> {
    img.as_raw()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|px| oxipng::RGBA8::new(px[0], px[1], px[2], px[3]))
        .collect()
}

pub fn perceptual_dssim(
    original: &image::RgbaImage,
    candidate: &image::RgbaImage,
) -> Result<f64, CompressionError> {
    if original.dimensions() != candidate.dimensions() {
        return Err(CompressionError::Perceptual(
            "Dimensões diferentes entre original e candidato.".to_owned(),
        ));
    }

    let orig_scaled = downscale_if_large(original);
    let cand_scaled = downscale_if_large(candidate);
    let orig = orig_scaled.as_ref().unwrap_or(original);
    let cand = cand_scaled.as_ref().unwrap_or(candidate);

    let attr = dssim_core::Dssim::new();
    let (cw, ch) = (orig.width() as usize, orig.height() as usize);
    let orig_img = attr
        .create_image_rgba(&to_dssim_rgba(orig), cw, ch)
        .ok_or_else(|| CompressionError::Perceptual("Falha ao criar imagem DSSIM.".to_owned()))?;
    let cand_img = attr
        .create_image_rgba(&to_dssim_rgba(cand), cw, ch)
        .ok_or_else(|| {
            CompressionError::Perceptual("Falha ao criar candidato DSSIM.".to_owned())
        })?;
    let (val, _) = attr.compare(&orig_img, cand_img);
    Ok(val.into())
}

pub fn search_by_dssim<F>(
    original: &image::RgbaImage,
    min: u32,
    max: u32,
    max_dssim: f64,
    mut encode_candidate: F,
) -> Result<Option<(u32, Vec<u8>, f64)>, CompressionError>
where
    F: FnMut(u32) -> Result<Vec<u8>, CompressionError>,
{
    let orig_scaled = downscale_if_large(original);
    let orig = orig_scaled.as_ref().unwrap_or(original);
    let (cw, ch) = (orig.width() as usize, orig.height() as usize);
    let attr = dssim_core::Dssim::new();
    let orig_img = attr
        .create_image_rgba(&to_dssim_rgba(orig), cw, ch)
        .ok_or_else(|| CompressionError::Perceptual("Falha ao criar imagem DSSIM.".to_owned()))?;

    let mut low = min;
    let mut high = max;
    let mut best: Option<(u32, Vec<u8>, f64)> = None;

    for _ in 0..6 {
        if low > high {
            break;
        }
        let mid = low + (high - low) / 2;
        let bytes = encode_candidate(mid)?;
        let decoded = image::load_from_memory(&bytes)?.to_rgba8();
        if decoded.dimensions() != original.dimensions() {
            return Err(CompressionError::Perceptual(
                "Dimensões diferentes entre original e candidato.".to_owned(),
            ));
        }
        let cand_scaled = downscale_if_large(&decoded);
        let cand = cand_scaled.as_ref().unwrap_or(&decoded);
        let cand_img = attr
            .create_image_rgba(&to_dssim_rgba(cand), cw, ch)
            .ok_or_else(|| {
                CompressionError::Perceptual("Falha ao criar candidato DSSIM.".to_owned())
            })?;
        let (val, _) = attr.compare(&orig_img, cand_img);
        let score: f64 = val.into();

        if score <= max_dssim {
            let is_smaller = best
                .as_ref()
                .is_none_or(|(_, best_bytes, _)| bytes.len() < best_bytes.len());
            if is_smaller {
                best = Some((mid, bytes, score));
            }
            if mid == min {
                break;
            }
            high = mid - 1;
        } else {
            low = mid + 1;
        }
    }

    Ok(best)
}

fn encode_jpeg(image: &DynamicImage, quality: u8) -> Result<Vec<u8>, CompressionError> {
    let rgb = image.to_rgb8();
    let mut comp = mozjpeg::Compress::new(mozjpeg::ColorSpace::JCS_RGB);
    comp.set_size(rgb.width() as usize, rgb.height() as usize);
    comp.set_quality(f32::from(quality));
    let mut comp = comp.start_compress(Vec::new())?;
    comp.write_scanlines(rgb.as_raw())?;
    comp.finish().map_err(Into::into)
}

fn encode_webp(image: &DynamicImage, quality: u8) -> Vec<u8> {
    let rgba = image.to_rgba8();
    webp::Encoder::from_rgba(rgba.as_raw(), rgba.width(), rgba.height())
        .encode(f32::from(quality))
        .to_vec()
}

fn cleanup_partial_output(path: PathBuf, operation: CompressionError) -> CompressionError {
    match fs::remove_file(&path) {
        Ok(()) => operation,
        Err(error) if error.kind() == io::ErrorKind::NotFound => operation,
        Err(source) => CompressionError::Cleanup {
            path,
            operation: operation.to_string(),
            source,
        },
    }
}
