use std::{io::Cursor, sync::Arc, time::Duration};

use gpui_kit::{BackgroundExecutor, RenderImage};
use image::{
    AnimationDecoder as _, Delay, DynamicImage, Frame, ImageDecoder as _, ImageError, ImageFormat,
    ImageReader, Limits, RgbaImage, codecs::gif::GifDecoder,
};
use matrix_workspace_core::{PROFILE_PICTURE_EDGE, WorkspaceThumbnail};

pub(crate) const PREVIEW_DIMENSION_LIMIT: u32 = 2048;
const PREVIEW_DECODER_LIMIT: u64 = 32 * 1024 * 1024;
const MAX_GIF_FRAMES: usize = 120;
const INLINE_ANIMATION_EDGE: u32 = 192;
const INLINE_ANIMATION_BYTES: u64 = 8 * 1024 * 1024;
const MIN_GIF_FRAME_DELAY: Duration = Duration::from_millis(20);

#[derive(Debug)]
pub(crate) enum RasterImageError {
    Unreadable,
    Unsupported,
    TooLarge,
    Invalid,
}

pub(crate) fn decode_raster(bytes: &[u8]) -> Result<DynamicImage, RasterImageError> {
    decode_static_image(raster_reader(bytes)?)
}

fn raster_reader(bytes: &[u8]) -> Result<ImageReader<Cursor<&[u8]>>, RasterImageError> {
    ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| RasterImageError::Unreadable)
}

fn decode_static_image(
    mut reader: ImageReader<Cursor<&[u8]>>,
) -> Result<DynamicImage, RasterImageError> {
    if !matches!(
        reader.format(),
        Some(ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP)
    ) {
        return Err(RasterImageError::Unsupported);
    }

    reader.limits(preview_limits());
    reader.decode().map_err(decode_error)
}

fn preview_limits() -> Limits {
    let mut limits = Limits::default();
    limits.max_image_width = Some(PREVIEW_DIMENSION_LIMIT);
    limits.max_image_height = Some(PREVIEW_DIMENSION_LIMIT);
    limits.max_alloc = Some(PREVIEW_DECODER_LIMIT);
    limits
}

fn decode_error(error: ImageError) -> RasterImageError {
    if matches!(error, ImageError::Limits(_)) {
        RasterImageError::TooLarge
    } else {
        RasterImageError::Invalid
    }
}

fn swap_red_and_blue(rgba: &mut RgbaImage) {
    // GPUI's image atlas expects BGRA pixels.
    for pixel in rgba.pixels_mut() {
        pixel.0.swap(0, 2);
    }
}

pub(crate) fn render_raster(image: DynamicImage) -> Arc<RenderImage> {
    let mut rgba = image.into_rgba8();
    swap_red_and_blue(&mut rgba);
    Arc::new(RenderImage::new([Frame::new(rgba)]))
}

fn render_thumbnail(image: DynamicImage) -> Arc<RenderImage> {
    // Keep at most a 2× raster for the inline card; the dialog owns the full
    // decoded image and doesn't reuse this smaller copy.
    const THUMBNAIL_RASTER_LIMIT: u32 = 640;
    let image = if image.width().max(image.height()) > THUMBNAIL_RASTER_LIMIT {
        image.thumbnail(THUMBNAIL_RASTER_LIMIT, THUMBNAIL_RASTER_LIMIT)
    } else {
        image
    };
    render_raster(image)
}

pub(crate) enum AttachmentImage {
    Thumbnail,
    Preview,
}

impl AttachmentImage {
    pub(crate) fn decode(self, bytes: &[u8]) -> Result<Arc<RenderImage>, RasterImageError> {
        let reader = raster_reader(bytes)?;
        if reader.format() != Some(ImageFormat::Gif) {
            let image = decode_static_image(reader)?;
            return Ok(match self {
                Self::Thumbnail => render_thumbnail(image),
                Self::Preview => render_raster(image),
            });
        }

        let decoder = gif_decoder(reader)?;
        match self {
            Self::Thumbnail => render_animation(decoder, true),
            Self::Preview => render_animation(decoder, false),
        }
    }
}

pub(crate) fn validate_gif(bytes: &[u8]) -> Result<(), RasterImageError> {
    let reader = raster_reader(bytes)?;
    if reader.format() != Some(ImageFormat::Gif) {
        return Err(RasterImageError::Unsupported);
    }
    let mut frames = bounded_gif_frames(gif_decoder(reader)?, false)?;
    frames.next().ok_or(RasterImageError::Invalid)??;
    for frame in frames {
        frame?;
    }
    Ok(())
}

fn gif_decoder(
    reader: ImageReader<Cursor<&[u8]>>,
) -> Result<GifDecoder<Cursor<&[u8]>>, RasterImageError> {
    let mut decoder = GifDecoder::new(reader.into_inner()).map_err(decode_error)?;
    if decoder.total_bytes() == 0 {
        return Err(RasterImageError::Invalid);
    }
    decoder.set_limits(preview_limits()).map_err(decode_error)?;
    Ok(decoder)
}

fn bounded_gif_frames(
    decoder: GifDecoder<Cursor<&[u8]>>,
    inline: bool,
) -> Result<impl Iterator<Item = Result<Frame, RasterImageError>> + '_, RasterImageError> {
    // GIF frames are composited onto the full canvas. Bound retained decoded
    // pixels separately from the decoder's transient allocation limit.
    let canvas_bytes = decoder.total_bytes();
    let mut frame_limit = (PREVIEW_DECODER_LIMIT / canvas_bytes).min(MAX_GIF_FRAMES as u64);
    if inline {
        let max_scaled_bytes = u64::from(INLINE_ANIMATION_EDGE).pow(2) * 4;
        let retained_limit = INLINE_ANIMATION_BYTES / canvas_bytes.min(max_scaled_bytes);
        frame_limit = frame_limit.min(retained_limit);
    }
    let frame_limit = frame_limit as usize;
    if frame_limit == 0 {
        return Err(RasterImageError::TooLarge);
    }
    // Explicit previews and validation check for an over-limit animation.
    // Inline playback stops before asking the decoder for another frame.
    Ok(decoder
        .into_frames()
        .take(frame_limit + usize::from(!inline))
        .enumerate()
        .map(move |(index, frame)| {
            if index == frame_limit {
                Err(RasterImageError::TooLarge)
            } else {
                frame.map_err(decode_error)
            }
        }))
}

fn render_animation(
    decoder: GifDecoder<Cursor<&[u8]>>,
    inline: bool,
) -> Result<Arc<RenderImage>, RasterImageError> {
    let mut animation = Vec::new();
    for frame in bounded_gif_frames(decoder, inline)? {
        let frame = frame?;
        let delay = if Duration::from(frame.delay()) < MIN_GIF_FRAME_DELAY {
            Delay::from_saturating_duration(MIN_GIF_FRAME_DELAY)
        } else {
            frame.delay()
        };
        let mut buffer = frame.into_buffer();
        if inline && buffer.width().max(buffer.height()) > INLINE_ANIMATION_EDGE {
            buffer = DynamicImage::ImageRgba8(buffer)
                .thumbnail(INLINE_ANIMATION_EDGE, INLINE_ANIMATION_EDGE)
                .into_rgba8();
        }
        swap_red_and_blue(&mut buffer);
        animation.push(Frame::from_parts(buffer, 0, 0, delay));
    }
    if animation.is_empty() {
        return Err(RasterImageError::Invalid);
    }
    Ok(Arc::new(RenderImage::new(animation)))
}

pub(crate) async fn decode_avatar(
    bytes: Vec<u8>,
    background: &BackgroundExecutor,
) -> Option<Arc<RenderImage>> {
    background
        .spawn(async move { avatar_bitmap(&bytes).map(render_raster) })
        .await
}

/// Prepare the displayed picture and its smaller persistent picker rendition together.
pub(crate) async fn decode_workspace_picture(
    bytes: Vec<u8>,
    background: &BackgroundExecutor,
) -> Option<(Arc<RenderImage>, Option<WorkspaceThumbnail>)> {
    background
        .spawn(async move {
            let bitmap = avatar_bitmap(&bytes)?;
            let thumbnail = workspace_thumbnail(&bitmap);
            Some((render_raster(bitmap), thumbnail))
        })
        .await
}

fn avatar_bitmap(bytes: &[u8]) -> Option<DynamicImage> {
    let edge = u32::from(PROFILE_PICTURE_EDGE);
    decode_raster(bytes)
        .ok()
        .map(|bitmap| bitmap.thumbnail(edge, edge))
}

pub(crate) fn workspace_thumbnail(bitmap: &DynamicImage) -> Option<WorkspaceThumbnail> {
    let mut buffer = Cursor::new(Vec::new());
    let edge = WorkspaceThumbnail::EDGE;
    bitmap
        .thumbnail(edge, edge)
        .write_to(&mut buffer, ImageFormat::Png)
        .ok()?;
    WorkspaceThumbnail::from_png(buffer.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{
        ExtendedColorType, ImageEncoder as _, Rgba,
        codecs::{gif::GifEncoder, jpeg::JpegEncoder, png::PngEncoder},
    };

    fn gif(width: u32, height: u32, frames: usize) -> Vec<u8> {
        let mut output = Vec::new();
        let mut encoder = GifEncoder::new(&mut output);
        for index in 0..frames {
            let pixel = if index % 2 == 0 {
                Rgba([255, 0, 0, 255])
            } else {
                Rgba([0, 0, 255, 255])
            };
            encoder
                .encode_frame(Frame::from_parts(
                    RgbaImage::from_pixel(width, height, pixel),
                    0,
                    0,
                    Delay::from_numer_denom_ms(100 * index as u32, 1),
                ))
                .unwrap();
        }
        drop(encoder);
        output
    }

    #[test]
    fn limits_raster_dimensions_and_uses_bgra_pixels() {
        let png = |width: u32| {
            let mut output = Vec::new();
            let pixels = [255, 0, 2, 255].repeat(width as usize);
            PngEncoder::new(&mut output)
                .write_image(&pixels, width, 1, ExtendedColorType::Rgba8)
                .unwrap();
            output
        };
        let image = render_raster(decode_raster(&png(1)).unwrap());
        assert_eq!(image.as_bytes(0), Some([2, 0, 255, 255].as_slice()));
        assert!(decode_raster(&png(PREVIEW_DIMENSION_LIMIT + 1)).is_err());
        assert!(decode_raster(b"<svg><rect/></svg>").is_err());
        assert!(decode_raster(b"\x89PNG\r\n\x1a\n").is_err());
    }

    #[test]
    fn scales_a_decoded_jpeg_without_cropping_its_aspect_ratio() {
        let mut jpeg = Vec::new();
        let pixels = [255, 0, 0].repeat(1_280 * 640);
        JpegEncoder::new(&mut jpeg)
            .encode(&pixels, 1_280, 640, ExtendedColorType::Rgb8)
            .unwrap();
        let thumbnail = render_thumbnail(decode_raster(&jpeg).unwrap());
        assert_eq!(
            (thumbnail.size(0).width.0, thumbnail.size(0).height.0),
            (640, 320)
        );
    }

    #[test]
    fn animates_gifs_in_thumbnails_and_expanded_previews() {
        let bytes = gif(3, 2, 2);
        let thumbnail = AttachmentImage::Thumbnail.decode(&bytes).unwrap();
        let preview = AttachmentImage::Preview.decode(&bytes).unwrap();
        assert_eq!(thumbnail.frame_count(), 2);
        assert_eq!(preview.frame_count(), 2);
        assert_eq!(thumbnail.size(0), preview.size(0));
        assert_eq!(&thumbnail.as_bytes(0).unwrap()[..4], &[0, 0, 255, 255]);
        assert_eq!(&preview.as_bytes(0).unwrap()[..4], &[0, 0, 255, 255]);
        assert_eq!(&preview.as_bytes(1).unwrap()[..4], &[255, 0, 0, 255]);
        assert_eq!(Duration::from(preview.delay(0)), MIN_GIF_FRAME_DELAY);
        assert_eq!(Duration::from(preview.delay(1)), Duration::from_millis(100));
        assert!(matches!(
            decode_raster(&bytes),
            Err(RasterImageError::Unsupported)
        ));
    }

    #[test]
    fn bounds_gif_canvas_size_frame_count_and_decoded_pixels() {
        let wide = gif(PREVIEW_DIMENSION_LIMIT + 1, 1, 1);
        for presentation in [AttachmentImage::Thumbnail, AttachmentImage::Preview] {
            assert!(matches!(
                presentation.decode(&wide),
                Err(RasterImageError::TooLarge)
            ));
        }
        let many = gif(2, 2, MAX_GIF_FRAMES + 1);
        assert_eq!(
            AttachmentImage::Thumbnail
                .decode(&many)
                .unwrap()
                .frame_count(),
            MAX_GIF_FRAMES
        );
        assert!(matches!(
            AttachmentImage::Preview.decode(&many),
            Err(RasterImageError::TooLarge)
        ));
        assert!(matches!(
            validate_gif(&many),
            Err(RasterImageError::TooLarge)
        ));
        let mut truncated = gif(8, 8, 2);
        truncated.truncate(truncated.len() - 6);
        assert!(validate_gif(&truncated).is_err());
        let dense = gif(1200, 1200, 6);
        assert!(matches!(
            AttachmentImage::Preview.decode(&dense),
            Err(RasterImageError::TooLarge)
        ));
        assert!(matches!(
            AttachmentImage::Preview.decode(b"GIF89a\x01"),
            Err(RasterImageError::Invalid)
        ));
        let mut zero_canvas = gif(2, 2, 1);
        zero_canvas[6..8].fill(0);
        assert!(matches!(
            AttachmentImage::Thumbnail.decode(&zero_canvas),
            Err(RasterImageError::Invalid)
        ));
    }
}
