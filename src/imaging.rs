//! Décodage des pochettes et logos d'applis en pixels BGRA prémultipliés.

use std::sync::atomic::{AtomicU64, Ordering};

use windows::Graphics::Imaging::{
    BitmapAlphaMode, BitmapBounds, BitmapDecoder, BitmapInterpolationMode, BitmapPixelFormat, BitmapTransform,
    ColorManagementMode, ExifOrientationMode,
};
use windows::Storage::Streams::{IRandomAccessStream, IRandomAccessStreamReference};
use windows::core::{Interface, Result};

/// Image carrée prête pour Direct2D.
pub struct Image {
    /// Identifiant unique, pour garder l'image en cache côté dessin.
    pub id: u64,
    pub w: u32,
    pub h: u32,
    /// BGRA prémultiplié, `w * 4` octets par ligne.
    pub px: Vec<u8>,
}

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// Ouvre l'image et la recadre au centre en un carré de `size` pixels.
/// Appels bloquants : à faire hors du fil de l'interface.
pub fn decode(source: &IRandomAccessStreamReference, size: u32) -> Result<Image> {
    let stream: IRandomAccessStream = source.OpenReadAsync()?.join()?.cast()?;
    let decoder = BitmapDecoder::CreateAsync(&stream)?.join()?;
    let (w, h) = (decoder.PixelWidth()?.max(1), decoder.PixelHeight()?.max(1));
    let scale = size as f64 / w.min(h) as f64;
    let sw = ((w as f64 * scale).round() as u32).max(size);
    let sh = ((h as f64 * scale).round() as u32).max(size);

    let t = BitmapTransform::new()?;
    t.SetScaledWidth(sw)?;
    t.SetScaledHeight(sh)?;
    t.SetInterpolationMode(BitmapInterpolationMode::Fant)?;
    t.SetBounds(BitmapBounds {
        X: (sw - size) / 2,
        Y: (sh - size) / 2,
        Width: size,
        Height: size,
    })?;

    let data = decoder
        .GetPixelDataTransformedAsync(
            BitmapPixelFormat::Bgra8,
            BitmapAlphaMode::Premultiplied,
            &t,
            ExifOrientationMode::RespectExifOrientation,
            ColorManagementMode::DoNotColorManage,
        )?
        .join()?;
    let px = data.DetachPixelData()?.to_vec();
    if px.len() < (size * size * 4) as usize {
        return Err(windows::core::Error::from_hresult(
            windows::Win32::Foundation::E_UNEXPECTED,
        ));
    }
    Ok(Image {
        id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
        w: size,
        h: size,
        px,
    })
}
