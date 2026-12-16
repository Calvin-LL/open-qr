//! QR codes in both directions: [`generate`] writes them and [`scan`] reads
//! them. Each half sits behind a Cargo feature of the same name, and both
//! are on by default.
//!
//! ```
//! # #[cfg(all(feature = "generate", feature = "scan"))] {
//! use open_qr::generate::{GenerateQrCodeInput, InputData, QrCode};
//! use open_qr::scan::{ScanOptions, Scanner};
//!
//! let input = GenerateQrCodeInput::new(InputData::text("https://example.com"));
//! let qr_code = QrCode::new(&input, None).unwrap();
//! let pixmap = qr_code.to_pixmap(Some(400));
//!
//! let scanner = Scanner::load().unwrap();
//! let (width, height) = (pixmap.width() as usize, pixmap.height() as usize);
//! let codes = scanner
//!     .scan_rgba(pixmap.data(), width, height, &ScanOptions::default())
//!     .unwrap();
//! // the host came out in upper case because that made the code smaller
//! assert_eq!(codes[0].text(), "https://EXAMPLE.COM");
//! # }
//! ```

#[cfg(feature = "generate")]
pub mod generate;
#[cfg(feature = "scan")]
pub mod scan;
