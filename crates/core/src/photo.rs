use crate::config::PhotoConfig;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct PhotoError(pub String);

/// Usable = bright enough (mean luma) and not flat (luma stddev).
pub fn photo_is_usable(jpeg: &[u8], cfg: &PhotoConfig) -> Result<bool, PhotoError> {
    let img = image::load_from_memory_with_format(jpeg, image::ImageFormat::Jpeg)
        .map_err(|e| PhotoError(e.to_string()))?
        .to_luma8();
    let (mean, stddev) = luma_stats(img.as_raw());
    Ok(mean >= f64::from(cfg.min_mean_luma) && stddev >= f64::from(cfg.min_luma_stddev))
}

pub(crate) fn luma_stats(px: &[u8]) -> (f64, f64) {
    let n = px.len() as f64;
    let mean = px.iter().map(|&p| f64::from(p)).sum::<f64>() / n;
    let var = px
        .iter()
        .map(|&p| (f64::from(p) - mean).powi(2))
        .sum::<f64>()
        / n;
    (mean, var.sqrt())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::testutil::{black_jpeg, textured_jpeg};

    fn cfg() -> crate::config::PhotoConfig {
        Config::embedded().photo
    }

    #[test]
    fn black_photo_rejected() {
        assert_eq!(photo_is_usable(&black_jpeg(), &cfg()), Ok(false));
    }

    #[test]
    fn flat_gray_rejected() {
        let img = image::GrayImage::from_pixel(64, 64, image::Luma([128]));
        let mut out = Vec::new();
        image::codecs::jpeg::JpegEncoder::new(&mut out)
            .encode_image(&img)
            .unwrap();
        assert_eq!(photo_is_usable(&out, &cfg()), Ok(false));
    }

    #[test]
    fn textured_photo_accepted() {
        assert_eq!(photo_is_usable(&textured_jpeg(), &cfg()), Ok(true));
    }

    #[test]
    fn dim_textured_photo_accepted() {
        let img = image::GrayImage::from_fn(64, 64, |x, y| {
            image::Luma([if (x / 8 + y / 8) % 2 == 0 { 10 } else { 50 }])
        });
        let mut out = Vec::new();
        image::codecs::jpeg::JpegEncoder::new(&mut out)
            .encode_image(&img)
            .unwrap();
        assert_eq!(photo_is_usable(&out, &cfg()), Ok(true));
    }

    #[test]
    fn garbage_bytes_error() {
        assert!(photo_is_usable(b"not a jpeg", &cfg()).is_err());
    }
}
