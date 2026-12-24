//! The codec that fits a picture to the limits `domain::image` sets (ADR 0095): the `image` crate
//! decodes a PNG, JPEG, GIF or WebP, draws one with a side over the limits smaller, and encodes the
//! result as the reference does (chunk-2x0z8mdn.js `sln`, `pUa` and `qI`).

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::codecs::webp::WebPEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageError, ImageFormat};

use crate::domain::image::{self as rules, Fitted, Format, Size};

/// A picture scaled to the limits when a side is over them, else none (chunk-2x0z8mdn.js `sln`):
/// what a paste does to the clipboard's picture before it is kept.
pub fn scale(bytes: &[u8]) -> Result<Option<Fitted>, String> {
    fitted(bytes, false)
}

/// A picture scaled to the limits, then sent as a JPEG within the budget when it is over it
/// (chunk-2x0z8mdn.js `qI`; chunk-apeq4vjx.js `ORa`): what a Read, a tool server's picture and a
/// sent paste go through. A [`rules::Fit`].
pub fn fit(bytes: &[u8]) -> Result<Option<Fitted>, String> {
    fitted(bytes, true)
}

fn fitted(bytes: &[u8], budget: bool) -> Result<Option<Fitted>, String> {
    let Some(format) = Format::of(bytes) else {
        return Ok(None);
    };
    let picture = match image::load_from_memory_with_format(bytes, image_format(format)) {
        Ok(picture) => picture,
        Err(error) => {
            let damaged = matches!(error, ImageError::Decoding(_) | ImageError::IoError(_));
            return rules::undecoded(bytes, damaged).map(|()| None);
        }
    };
    let original = Size {
        width: picture.width(),
        height: picture.height(),
    };
    let displayed = rules::fitted(original);
    let (picture, scaled) = if displayed == original {
        (picture, None)
    } else {
        let drawn = rules::drawn(original, displayed);
        let picture = picture.resize_exact(drawn.width, drawn.height, FilterType::Lanczos3);
        let scaled = encode(&picture, rules::output(format));
        (picture, scaled)
    };
    // A picture that a codec failed to encode goes as it is; the many-image refusal still replaces
    // one over the Provider's limit.
    let current = scaled.as_deref().unwrap_or(bytes);
    let budgeted = if budget && current.len() > rules::BUDGET {
        let jpeg = Format::of(current) == Some(Format::Jpeg);
        rules::within_budget(current, jpeg, |quality| jpeg_of(&picture, quality))
    } else {
        None
    };
    Ok(budgeted.or(scaled).map(|bytes| Fitted {
        bytes,
        original,
        displayed,
    }))
}

fn image_format(format: Format) -> ImageFormat {
    match format {
        Format::Png => ImageFormat::Png,
        Format::Jpeg => ImageFormat::Jpeg,
        Format::Gif => ImageFormat::Gif,
        Format::Webp => ImageFormat::WebP,
    }
}

/// `picture` encoded as `format`: a JPEG at [`rules::QUALITY`], a WebP lossless, the only WebP
/// this codec writes (the reference's is lossy at its default quality).
fn encode(picture: &DynamicImage, format: Format) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let written = match format {
        Format::Jpeg => return jpeg_of(picture, rules::QUALITY),
        Format::Webp => picture.write_with_encoder(WebPEncoder::new_lossless(&mut out)),
        Format::Png | Format::Gif => picture.write_with_encoder(PngEncoder::new(&mut out)),
    };
    written.ok().map(|()| out)
}

/// `picture` as a JPEG at `quality`, its alpha dropped.
fn jpeg_of(picture: &DynamicImage, quality: u8) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let encoder = JpegEncoder::new_with_quality(&mut out, quality);
    picture.write_with_encoder(encoder).ok().map(|()| out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage};

    fn encoded(picture: &DynamicImage, format: Format) -> Vec<u8> {
        let mut out = Vec::new();
        match format {
            Format::Png => picture.write_with_encoder(PngEncoder::new(&mut out)),
            Format::Jpeg => picture.write_with_encoder(JpegEncoder::new(&mut out)),
            Format::Gif => picture.write_to(&mut std::io::Cursor::new(&mut out), ImageFormat::Gif),
            Format::Webp => picture.write_with_encoder(WebPEncoder::new_lossless(&mut out)),
        }
        .unwrap();
        out
    }

    /// A picture of `width` by `height` in `format`, a gradient that compresses well.
    fn picture(width: u32, height: u32, format: Format) -> Vec<u8> {
        let pixels = RgbImage::from_fn(width, height, |x, y| {
            Rgb([(x % 256) as u8, (y % 256) as u8, 128])
        });
        encoded(&DynamicImage::ImageRgb8(pixels), format)
    }

    /// A PNG of `width` by `height` of noise, which does not compress.
    fn noise(width: u32, height: u32) -> Vec<u8> {
        let mut seed = 1u32;
        let mut next = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 24) as u8
        };
        let pixels = RgbImage::from_fn(width, height, |_, _| Rgb([next(), next(), next()]));
        encoded(&DynamicImage::ImageRgb8(pixels), Format::Png)
    }

    fn size_of(bytes: &[u8]) -> Size {
        let picture = image::load_from_memory(bytes).unwrap();
        Size {
            width: picture.width(),
            height: picture.height(),
        }
    }

    fn sized(width: u32, height: u32) -> Size {
        Size { width, height }
    }

    /// A picture with a side over 2000 pixels is drawn inside the fitted size and encoded as `ue`
    /// says (chunk-2x0z8mdn.js): a JPEG and a WebP keep their format, a PNG and a GIF become a PNG;
    /// a paste's scaling does the same.
    #[test]
    fn a_picture_over_the_limit_is_scaled_in_its_format_or_as_a_png() {
        let cases = [
            (Format::Png, sized(3200, 100), Format::Png, sized(2000, 63)),
            (Format::Jpeg, sized(2100, 30), Format::Jpeg, sized(2000, 29)),
            (Format::Gif, sized(30, 3000), Format::Png, sized(20, 2000)),
            (Format::Webp, sized(4000, 20), Format::Webp, sized(2000, 10)),
        ];
        for (format, size, sent, drawn) in cases {
            let bytes = picture(size.width, size.height, format);
            for fitted in [fit(&bytes), scale(&bytes)] {
                let fitted = fitted.unwrap().unwrap();
                assert_eq!(Format::of(&fitted.bytes), Some(sent), "{format:?}");
                assert_eq!(size_of(&fitted.bytes), drawn, "{format:?}");
                assert_eq!(fitted.original, size);
                assert_eq!(fitted.displayed, rules::fitted(size));
                assert_eq!(fitted.image().media_type, sent.media_type());
            }
        }
    }

    /// A picture within the limits and within 512,000 bytes goes as it is, as do bytes that are no
    /// picture.
    #[test]
    fn a_picture_within_the_limits_and_the_budget_goes_as_it_is() {
        for bytes in [
            picture(2000, 20, Format::Png),
            picture(640, 480, Format::Jpeg),
            b"not a picture at all".to_vec(),
        ] {
            assert_eq!(fit(&bytes), Ok(None));
            assert_eq!(scale(&bytes), Ok(None));
        }
    }

    /// A picture within the limits but over 512,000 bytes is sent as the JPEG `pUa` finds within
    /// them, at its own size and with nothing to tell the Model; a paste keeps it as it is until
    /// it is sent.
    #[test]
    fn a_picture_over_the_budget_goes_as_a_jpeg_within_it() {
        let bytes = noise(600, 600);
        assert!(bytes.len() > rules::BUDGET, "{}", bytes.len());
        let fitted = fit(&bytes).unwrap().unwrap();
        assert_eq!(Format::of(&fitted.bytes), Some(Format::Jpeg));
        assert!(
            fitted.bytes.len() <= rules::BUDGET,
            "{}",
            fitted.bytes.len()
        );
        assert_eq!(size_of(&fitted.bytes), sized(600, 600));
        assert_eq!(
            (fitted.original, fitted.displayed),
            (sized(600, 600), sized(600, 600))
        );
        assert_eq!(fitted.note(None), None);
        assert_eq!(scale(&bytes), Ok(None));
    }

    /// A picture the codec cannot decode goes as it is when its header is within the limits, and
    /// is refused with the reason when it is not (chunk-2x0z8mdn.js `sln`, `fe`).
    #[test]
    fn a_damaged_picture_goes_as_it_is_only_within_the_limits() {
        let small = picture(100, 100, Format::Png);
        assert_eq!(fit(&small[..small.len() / 2]), Ok(None));
        let wide = picture(3200, 100, Format::Png);
        let refused = fit(&wide[..wide.len() / 2]).unwrap_err();
        assert!(
            refused.starts_with(
                "Unable to resize image \u{2014} its pixels could not be decoded (the file may be \
                 damaged, or use an encoding Ryuzi cannot read), and at 3200x100px it is over"
            ),
            "{refused}"
        );
    }
}
