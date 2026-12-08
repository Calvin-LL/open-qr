//! QR codes in both directions: [`generate`] writes them and [`scan`] reads
//! them. Each half sits behind a Cargo feature of the same name, and both
//! are on by default.
//!
//! ```
//! # #[cfg(all(feature = "generate", feature = "scan"))] {
//! use oqr::generate::{GenerateQrCodeInput, InputData, QrCode};
//! use oqr::scan::Scanner;
//!
//! let input = GenerateQrCodeInput::new(InputData::text("https://example.com/menu"));
//! let qr_code = QrCode::new(&input, None).unwrap();
//! let pixmap = qr_code.to_pixmap(Some(400));
//!
//! let scanner = Scanner::load().unwrap();
//! let codes = scanner
//!     .scan_rgba(pixmap.data(), pixmap.width() as usize, pixmap.height() as usize)
//!     .unwrap();
//! // the scheme and host came out in upper case because that made the code smaller
//! assert_eq!(codes[0].text(), "HTTPS://EXAMPLE.COM/menu");
//! # }
//! ```

#[cfg(feature = "generate")]
pub mod generate;
#[cfg(feature = "scan")]
pub mod scan;
