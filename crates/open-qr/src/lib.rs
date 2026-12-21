//! QR codes in both directions: [`generate`] writes them and [`scan`] reads
//! them. Each half sits behind a Cargo feature of the same name, and drawing
//! codes as PNG or pixels sits behind `raster`. All three are on by default.
//!
//! ```
//! # #[cfg(all(feature = "raster", feature = "scan"))] {
//! use open_qr::{generate::QrCode, scan::{RgbaImage, Scanner}};
//!
//! let qr_code = QrCode::new("https://example.com")?;
//! let pixels = qr_code.to_rgba(400)?;
//!
//! let codes = Scanner::load()?.scan(RgbaImage::new(&pixels, 400, 400)?)?;
//! // the host came out in upper case because that made the code smaller
//! assert_eq!(codes[0].text(), "https://EXAMPLE.COM");
//! # }
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

#[cfg(feature = "generate")]
pub mod generate;
#[cfg(feature = "scan")]
pub mod scan;
// each half alone uses only some of the shared types
#[cfg_attr(
    not(all(feature = "generate", feature = "scan", feature = "metadata")),
    allow(dead_code)
)]
mod symbol;
