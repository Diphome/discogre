//! Pochettes : Cover Art Archive et redimensionnement.

use crate::{MetadataError, http_client};

const CAA_BASE: &str = "https://coverartarchive.org";

/// Télécharge la pochette avant d'une release et la ramène à `max_size` px
/// (plus grand côté), en JPEG.
pub fn fetch_front(release_id: &str, max_size: u32) -> Result<Vec<u8>, MetadataError> {
    fetch_front_from(CAA_BASE, release_id, max_size)
}

pub fn fetch_front_from(
    base: &str,
    release_id: &str,
    max_size: u32,
) -> Result<Vec<u8>, MetadataError> {
    // Vignettes CAA disponibles : 250, 500, 1200 px.
    let size = match max_size {
        0..=250 => "250",
        251..=500 => "500",
        _ => "1200",
    };
    let resp = http_client()?
        .get(format!(
            "{}/release/{release_id}/front-{size}",
            base.trim_end_matches('/')
        ))
        .send()?;
    match resp.status().as_u16() {
        200 => {}
        404 => return Err(MetadataError::NotFound),
        s => {
            return Err(MetadataError::Network(format!(
                "Cover Art Archive : HTTP {s}"
            )));
        }
    }
    let bytes = resp.bytes()?.to_vec();
    resize_jpeg(&bytes, max_size)
}

/// Redimensionne si nécessaire et réencode en JPEG.
pub fn resize_jpeg(bytes: &[u8], max_size: u32) -> Result<Vec<u8>, MetadataError> {
    let img =
        image::load_from_memory(bytes).map_err(|e| MetadataError::Parse(format!("image : {e}")))?;
    let is_jpeg = matches!(image::guess_format(bytes), Ok(image::ImageFormat::Jpeg));
    if img.width().max(img.height()) <= max_size && is_jpeg {
        return Ok(bytes.to_vec());
    }
    let img = if img.width().max(img.height()) > max_size {
        img.resize(max_size, max_size, image::imageops::FilterType::Lanczos3)
    } else {
        img
    };
    let mut out = std::io::Cursor::new(Vec::new());
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 90)
        .encode_image(&img.to_rgb8())
        .map_err(|e| MetadataError::Parse(format!("encodage JPEG : {e}")))?;
    Ok(out.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testserver::{Route, serve};

    fn png(w: u32, h: u32) -> Vec<u8> {
        let img = image::RgbImage::from_pixel(w, h, image::Rgb([200, 10, 10]));
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    #[test]
    fn downloads_and_resizes() {
        let srv = serve(vec![Route {
            prefix: "/release/rel-1/front-500",
            status: 200,
            body: png(800, 400),
        }]);
        let jpg = fetch_front_from(&srv.base, "rel-1", 400).unwrap();
        let img = image::load_from_memory(&jpg).unwrap();
        assert_eq!((img.width(), img.height()), (400, 200));
        assert_eq!(image::guess_format(&jpg).unwrap(), image::ImageFormat::Jpeg);
        assert!(matches!(
            fetch_front_from(&srv.base, "absent", 400),
            Err(MetadataError::NotFound)
        ));
    }
}
