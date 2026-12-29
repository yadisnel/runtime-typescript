//! The encoder of still pictures of `ravif`, over the pixels of an image as bytes and in one thread.

use crate::clean_alpha::cleaned;
use crate::container::{self, Picture};
use crate::rav1e::prelude::*;

/// The bytes of a pixel: red, green, blue and alpha, which does not multiply the others.
pub const CHANNELS: usize = 4;
/// The most that a quality may be.
pub const BEST_QUALITY: u8 = 100;
/// The speed that gives nothing away for time; 0 is the slowest one.
pub const FASTEST: u8 = 10;
/// The bits of a sample. With ten the colours lose less than with eight, and the files are smaller.
const DEPTH: u8 = 10;
/// How much red, green and blue there is in the light of BT.601.
const BT601: [f32; 3] = [0.2990, 0.5870, 0.1140];

/// Why there is no file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// The bytes are not those of an image of that size.
    Pixels,
    /// The format does not hold an image of that size.
    Size,
    /// The encoder stopped.
    Encoder(EncoderStatus),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Pixels => f.write_str("the bytes are not those of an image of that size"),
            Self::Size => f.write_str("AVIF does not hold an image of that size"),
            Self::Encoder(status) => write!(f, "the encoder of AV1 stopped: {status}"),
        }
    }
}

impl std::error::Error for Error {}

/// How an image is encoded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    /// From 1 to [`BEST_QUALITY`].
    pub quality: u8,
    /// From 0 to [`FASTEST`].
    pub speed: u8,
}

/// The file of the image of `width` by `height` with the bytes of `pixels`, [`CHANNELS`] for each one.
///
/// # Errors
///
/// When the bytes are not those of an image of that size, or the format does not hold it.
pub fn encode(pixels: &[u8], width: u32, height: u32, options: Options) -> Result<Vec<u8>, Error> {
    let size = Size { width: width as usize, height: height as usize };
    let (pixels, rest) = pixels.as_chunks::<CHANNELS>();
    if !rest.is_empty() || size.width.checked_mul(size.height) != Some(pixels.len()) {
        return Err(Error::Pixels);
    }
    let quality = f32::from(options.quality.clamp(1, BEST_QUALITY));
    let speed = options.speed.min(FASTEST);
    let opaque = pixels.iter().all(|pixel| pixel[3] == u8::MAX);
    let clean = if opaque { None } else { cleaned(pixels, size.width) };
    let shown = clean.as_deref().unwrap_or(pixels);

    let color = encoded(settings(size, quality, speed, ChromaSampling::Cs444), |frame| {
        fill_color(frame, shown, size.width);
    })?;
    let alpha = if opaque {
        None
    } else {
        let chosen = settings(size, quality_of_alpha(quality), speed, ChromaSampling::Cs400);
        Some(encoded(chosen, |frame| fill_alpha(frame, shown, size.width))?)
    };
    let alpha = alpha.as_deref().map(|data| Picture { data, profile: 0 });
    Ok(container::file(&Picture { data: &color, profile: 1 }, alpha.as_ref(), width, height))
}

/// The size of an image as places in memory.
#[derive(Clone, Copy)]
struct Size {
    width: usize,
    height: usize,
}

/// The quality of the alpha, whose defects are seen more than those of the colour.
fn quality_of_alpha(quality: f32) -> f32 {
    ((quality + 100.) / 2.).min(quality + quality / 4. + 2.)
}

/// A sample of eight bits as one of ten.
fn to_ten(x: u8) -> u16 {
    (u16::from(x) << 2) | (u16::from(x) >> 6)
}

/// The light and the two colours of a pixel, with [`DEPTH`] bits.
fn to_ycbcr(pixel: [u8; CHANNELS]) -> [u16; 3] {
    let [red, green, blue, _] = pixel.map(f32::from);
    let max_value = ((1 << DEPTH) - 1) as f32;
    let scale = max_value / 255.;
    let shift = (max_value * 0.5).round();
    let y = (scale * BT601[2]).mul_add(blue, (scale * BT601[0]).mul_add(red, scale * BT601[1] * green));
    let cb = blue.mul_add(scale, -y).mul_add(0.5 / (1. - BT601[2]), shift);
    let cr = red.mul_add(scale, -y).mul_add(0.5 / (1. - BT601[0]), shift);
    [y, cb, cr].map(|sample| sample.round() as u16)
}

fn quality_to_quantizer(quality: f32) -> u8 {
    let q = quality / 100.;
    let x = if q >= 0.82 {
        (1. - q) * 2.6
    } else if q > 0.25 {
        q.mul_add(-0.5, 1. - 0.125)
    } else {
        1. - q
    };
    (x * 255.).round() as u8
}

/// Puts the colours of `pixels` in the three planes of `frame`.
fn fill_color(frame: &mut Frame<u16>, pixels: &[[u8; CHANNELS]], width: usize) {
    let [y, u, v] = &mut frame.planes;
    let (mut y, mut u, mut v) =
        (y.mut_slice(Default::default()), u.mut_slice(Default::default()), v.mut_slice(Default::default()));
    let planes = y.rows_iter_mut().zip(u.rows_iter_mut()).zip(v.rows_iter_mut());
    for (row, ((y, u), v)) in pixels.chunks_exact(width).zip(planes) {
        for (((pixel, y), u), v) in row.iter().zip(y).zip(u).zip(v) {
            [*y, *u, *v] = to_ycbcr(*pixel);
        }
    }
}

/// Puts the alpha of `pixels` in the only plane of `frame`.
fn fill_alpha(frame: &mut Frame<u16>, pixels: &[[u8; CHANNELS]], width: usize) {
    let mut y = frame.planes[0].mut_slice(Default::default());
    for (row, y) in pixels.chunks_exact(width).zip(y.rows_iter_mut()) {
        for (pixel, y) in row.iter().zip(y) {
            *y = to_ten(pixel[3]);
        }
    }
}

/// How `rav1e` encodes a plane or three of `size` at `quality`.
fn settings(size: Size, quality: f32, speed: u8, sampling: ChromaSampling) -> EncoderConfig {
    let quantizer = quality_to_quantizer(quality);
    let srgb = ColorDescription {
        color_primaries: ColorPrimaries::BT709,
        transfer_characteristics: TransferCharacteristics::SRGB,
        matrix_coefficients: MatrixCoefficients::BT601,
    };
    EncoderConfig {
        width: size.width,
        height: size.height,
        time_base: Rational::new(1, 1),
        bit_depth: usize::from(DEPTH),
        chroma_sampling: sampling,
        pixel_range: PixelRange::Full,
        color_description: (sampling == ChromaSampling::Cs444).then_some(srgb),
        still_picture: true,
        min_key_frame_interval: 0,
        max_key_frame_interval: 0,
        quantizer: usize::from(quantizer),
        min_quantizer: quantizer,
        tune: Tune::Psychovisual,
        speed_settings: speed_settings(speed, quantizer),
        ..EncoderConfig::with_speed_preset(speed)
    }
}

/// The steps of the encoder at `speed` that a still picture gains with, as `ravif` chose them. The two filters
/// that smooth the edges of blocks give from 0.1 to 0.2 dB more over a quality of 55 for the same bytes.
fn speed_settings(speed: u8, quantizer: u8) -> SpeedSettings {
    let fine = quantizer < quality_to_quantizer(55.);
    let rough = quantizer > quality_to_quantizer(80.);
    let mut chosen = SpeedSettings::from_preset(speed);
    chosen.multiref = false;
    chosen.rdo_lookahead_frames = 1;
    chosen.scene_detection_mode = SceneDetectionSpeed::None;
    chosen.motion.include_near_mvs = false;
    chosen.motion.use_satd_subpel = false;
    chosen.partition.partition_range = blocks(speed, fine, rough);
    chosen.partition.encode_bottomup = speed <= 2;
    chosen.prediction.prediction_modes =
        if speed <= 1 { PredictionModesSetting::ComplexAll } else { PredictionModesSetting::Simple };
    chosen.prediction.fine_directional_intra = speed <= 6;
    chosen.sgr_complexity = if speed <= 2 { SGRComplexityLevel::Full } else { SGRComplexityLevel::Reduced };
    chosen.transform.rdo_tx_decision = speed <= 4 && !rough;
    chosen.transform.reduced_tx_set = speed == 4 || speed >= 9;
    chosen.transform.enable_inter_tx_split = speed >= 9;
    chosen.transform.tx_domain_rate = speed >= 10;
    chosen.fast_deblock = speed >= 7 && !rough;
    chosen.lrf = fine && speed <= 8;
    chosen.cdef = fine && speed <= 9;
    chosen
}

/// The smallest and the largest block that the encoder tries.
fn blocks(speed: u8, fine: bool, rough: bool) -> PartitionRange {
    let (small, middle, large) = (BlockSize::BLOCK_4X4, BlockSize::BLOCK_8X8, BlockSize::BLOCK_16X16);
    match speed {
        0 if !rough => PartitionRange::new(small, BlockSize::BLOCK_64X64),
        1 if fine && !rough => PartitionRange::new(small, BlockSize::BLOCK_64X64),
        2 if fine && !rough => PartitionRange::new(small, BlockSize::BLOCK_32X32),
        0..=4 => PartitionRange::new(small, large),
        5..=8 => PartitionRange::new(middle, large),
        _ => PartitionRange::new(large, large),
    }
}

/// The picture of AV1 with the frame that `fill` leaves.
fn encoded(chosen: EncoderConfig, fill: impl FnOnce(&mut Frame<u16>)) -> Result<Vec<u8>, Error> {
    let mut context: Context<u16> = Config::new().with_encoder_config(chosen).new_context().map_err(|_| Error::Size)?;
    let mut frame = context.new_frame();
    fill(&mut frame);
    context.send_frame(frame).map_err(Error::Encoder)?;
    context.flush();
    let mut data = Vec::new();
    loop {
        match context.receive_packet() {
            Ok(packet) => data.extend_from_slice(&packet.data),
            Err(EncoderStatus::Encoded) => {}
            Err(EncoderStatus::LimitReached) => return Ok(data),
            Err(status) => return Err(Error::Encoder(status)),
        }
    }
}
