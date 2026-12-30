use super::*;

use crate::test_support as support;
use crate::{Fit, ImageBudget, MediaType, Refusal, detect};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- fit

#[test]
fn test_fit_within_budget_answers_pass_through() -> Result<()> {
    // -- Setup & Fixtures
    let bytes = support::encode(8, 6, image::ImageFormat::Png)?;
    let budget = budget(64, 10_000, 1_000_000);

    // -- Exec
    let fitted = fit(&bytes, MediaType::Png, &budget)?;

    // -- Check
    assert_eq!(fitted, Fit::PassThrough);
    Ok(())
}

#[test]
fn test_fit_exceeds_edge_answers_resized_png() -> Result<()> {
    // -- Setup & Fixtures
    let bytes = support::encode(40, 20, image::ImageFormat::Png)?;
    let budget = budget(10, 1_000_000, 10_000_000);

    // -- Exec
    let fitted = fit(&bytes, MediaType::Png, &budget)?;

    // -- Check
    let Fit::Resized {
        bytes: out,
        media_type,
        width,
        height,
    } = fitted
    else {
        return Err("an oversized image must be resized".into());
    };
    assert_eq!(media_type, MediaType::Png);
    assert_eq!((width, height), (10, 5));
    assert_eq!(detect(&out).media_type, Some(MediaType::Png));
    assert_eq!(
        support::decoded_size(&out, image::ImageFormat::Png)?,
        (width, height)
    );
    Ok(())
}

#[test]
fn test_fit_exceeds_pixel_area_answers_resized() -> Result<()> {
    // -- Setup & Fixtures
    let bytes = support::encode(40, 40, image::ImageFormat::Png)?;
    let budget = budget(64, 400, 10_000_000);

    // -- Exec
    let fitted = fit(&bytes, MediaType::Png, &budget)?;

    // -- Check
    let Fit::Resized { width, height, .. } = fitted else {
        return Err("an image over the pixel area must be resized".into());
    };
    assert_eq!((width, height), (20, 20));
    assert!(u64::from(width) * u64::from(height) <= 400);
    Ok(())
}

#[test]
fn test_fit_exceeds_edge_and_pixel_area_keeps_aspect_ratio() -> Result<()> {
    // -- Setup & Fixtures
    let bytes = support::encode(100, 50, image::ImageFormat::Png)?;
    let budget = budget(20, 100, 10_000_000);

    // -- Exec
    let fitted = fit(&bytes, MediaType::Png, &budget)?;

    // -- Check
    let Fit::Resized { width, height, .. } = fitted else {
        return Err("an image over both limits must be resized".into());
    };
    assert!(
        width <= 20 && height <= 20,
        "{width}x{height} exceeds the edge"
    );
    assert!(
        u64::from(width) * u64::from(height) <= 100,
        "{width}x{height} exceeds the pixel area"
    );
    assert!(
        (i64::from(width) - 2 * i64::from(height)).abs() <= 1,
        "{width}x{height} must keep the 2:1 aspect ratio"
    );
    Ok(())
}

#[test]
fn test_fit_exceeds_edge_answers_resized_jpeg_for_jpeg_input() -> Result<()> {
    // -- Setup & Fixtures
    let bytes = support::encode(40, 20, image::ImageFormat::Jpeg)?;
    let budget = budget(10, 1_000_000, 10_000_000);

    // -- Exec
    let fitted = fit(&bytes, MediaType::Jpeg, &budget)?;

    // -- Check
    let Fit::Resized {
        bytes: out,
        media_type,
        width,
        height,
    } = fitted
    else {
        return Err("an oversized jpeg must be resized".into());
    };
    assert_eq!(media_type, MediaType::Jpeg);
    assert_eq!(detect(&out).media_type, Some(MediaType::Jpeg));
    assert_eq!(
        support::decoded_size(&out, image::ImageFormat::Jpeg)?,
        (width, height)
    );
    Ok(())
}

#[test]
fn test_fit_exceeds_edge_answers_resized_jpeg_for_gif_input() -> Result<()> {
    // -- Setup & Fixtures
    let bytes = support::encode(40, 20, image::ImageFormat::Gif)?;
    let budget = budget(10, 1_000_000, 10_000_000);

    // -- Exec
    let fitted = fit(&bytes, MediaType::Gif, &budget)?;

    // -- Check
    let Fit::Resized {
        bytes: out,
        media_type,
        width,
        height,
    } = fitted
    else {
        return Err("an oversized gif must be resized".into());
    };
    assert_eq!(media_type, MediaType::Jpeg);
    assert_eq!(detect(&out).media_type, Some(MediaType::Jpeg));
    assert_eq!(
        support::decoded_size(&out, image::ImageFormat::Jpeg)?,
        (width, height)
    );
    Ok(())
}

#[test]
fn test_fit_exceeds_edge_answers_resized_jpeg_for_webp_input() -> Result<()> {
    // -- Setup & Fixtures
    let bytes = support::encode(40, 20, image::ImageFormat::WebP)?;
    let budget = budget(10, 1_000_000, 10_000_000);

    // -- Exec
    let fitted = fit(&bytes, MediaType::Webp, &budget)?;

    // -- Check
    let Fit::Resized {
        bytes: out,
        media_type,
        width,
        height,
    } = fitted
    else {
        return Err("an oversized webp must be resized".into());
    };
    assert_eq!(media_type, MediaType::Jpeg);
    assert_eq!(detect(&out).media_type, Some(MediaType::Jpeg));
    assert_eq!(
        support::decoded_size(&out, image::ImageFormat::Jpeg)?,
        (width, height)
    );
    Ok(())
}

#[test]
fn test_fit_exceeds_bytes_only_answers_resized() -> Result<()> {
    // -- Setup & Fixtures
    let bytes = support::encode(8, 6, image::ImageFormat::Png)?;
    let budget = budget(64, 10_000, 1);

    // -- Exec
    let fitted = fit(&bytes, MediaType::Png, &budget)?;

    // -- Check
    let Fit::Resized { width, height, .. } = fitted else {
        return Err("a byte-budget overrun must take the resize branch".into());
    };
    assert_eq!((width, height), (8, 6));
    Ok(())
}

#[test]
fn test_fit_corrupt_image_answers_refused_decode_failed() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10];
    bytes.extend_from_slice(b"JFIF\0");
    bytes.extend_from_slice(&[0x01, 0x01, 0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00]);
    bytes.extend_from_slice(b"not a jpeg body");
    let budget = budget(10, 1_000, 4);

    // -- Exec
    let fitted = fit(&bytes, MediaType::Jpeg, &budget)?;

    // -- Check
    assert!(
        matches!(fitted, Fit::Refused(Refusal::DecodeFailed(_))),
        "a corrupt image must be refused: {fitted:?}"
    );
    Ok(())
}

// endregion: --- fit

// region:    --- Test Support

fn budget(max_edge_px: u32, max_pixels: u64, max_bytes: u64) -> ImageBudget {
    ImageBudget {
        max_edge_px,
        max_pixels,
        max_bytes,
    }
}

// endregion: --- Test Support
