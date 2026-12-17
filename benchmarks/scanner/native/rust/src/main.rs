// Run one Rust reader over the lossless RGBA frames from export-frames.mjs.
use open_qr::scan::{Effort, RgbaImage, ScanOptions, Scanner};
use rxing::common::HybridBinarizer;
use rxing::multi::{MultipleBarcodeReader, qrcode::QRCodeMultiReader};
use rxing::{BinaryBitmap, DecodeHints, Exceptions, Luma8LuminanceSource};
use serde_json::{Map, json};
use std::error::Error;
use std::fs::File;
use std::time::Instant;

enum Reader {
    OpenQr(Scanner, ScanOptions),
    Rxing(QRCodeMultiReader),
    Rqrr,
}

impl Reader {
    fn scan(&mut self, rgba: &[u8], width: usize, height: usize) -> Result<Vec<String>, String> {
        // Same luminance weights as ZXing's RGBLuminanceSource.
        let gray = |p: &[u8]| ((p[0] as u16 + 2 * p[1] as u16 + p[2] as u16) / 4) as u8;
        match self {
            Self::OpenQr(scanner, options) => {
                let codes = RgbaImage::new(rgba, width, height)
                    .and_then(|image| scanner.scan_with(image, options))
                    .map_err(|error| error.to_string())?;
                Ok(codes.iter().map(|code| code.text()).collect())
            }
            Self::Rxing(reader) => {
                let pixels = rgba.chunks_exact(4).map(gray).collect();
                let source = Luma8LuminanceSource::new(pixels, width as u32, height as u32)
                    .map_err(|error| error.to_string())?;
                let mut image = BinaryBitmap::new(HybridBinarizer::new(source));
                let hints = DecodeHints {
                    TryHarder: Some(true),
                    ..DecodeHints::default()
                };
                match reader.decode_multiple_with_hints(&mut image, &hints) {
                    Ok(codes) => Ok(codes.iter().map(|code| code.getText().to_owned()).collect()),
                    Err(
                        Exceptions::NotFoundException(_)
                        | Exceptions::FormatException(_)
                        | Exceptions::ChecksumException(_),
                    ) => Ok(Vec::new()),
                    Err(error) => Err(error.to_string()),
                }
            }
            Self::Rqrr => {
                let mut image =
                    rqrr::PreparedImage::prepare_from_greyscale(width, height, |x, y| {
                        gray(&rgba[(y * width + x) * 4..])
                    });
                Ok(image
                    .detect_grids()
                    .iter()
                    .filter_map(|grid| grid.decode().ok().map(|(_, text)| text))
                    .collect())
            }
        }
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let mut reader = match args.next().as_deref() {
        Some("open-qr") => Reader::OpenQr(Scanner::load()?, ScanOptions::default()),
        Some("open-qr-medium") => Reader::OpenQr(
            Scanner::load()?,
            ScanOptions {
                effort: Effort::Medium,
            },
        ),
        Some("open-qr-low") => Reader::OpenQr(
            Scanner::load()?,
            ScanOptions {
                effort: Effort::Low,
            },
        ),
        Some("rxing") => Reader::Rxing(QRCodeMultiReader::new()),
        Some("rqrr") => Reader::Rqrr,
        _ => {
            return Err(
                "usage: open-qr-scanner-bench <open-qr|open-qr-medium|open-qr-low|rxing|rqrr> <frames>".into(),
            );
        }
    };
    let directory = std::path::PathBuf::from(args.next().ok_or("expected frames directory")?);
    let manifest: Vec<serde_json::Value> =
        serde_json::from_reader(File::open(directory.join("manifest.json"))?)?;
    let mut scans = Map::new();
    for frame in manifest {
        let file = frame["file"].as_str().ok_or("missing filename")?;
        let mut png = png::Decoder::new(File::open(directory.join(file))?).read_info()?;
        let mut rgba = vec![0; png.output_buffer_size()];
        let info = png.next_frame(&mut rgba)?;
        assert_eq!(info.color_type, png::ColorType::Rgba);
        assert_eq!(info.bit_depth, png::BitDepth::Eight);
        let mut scan = || reader.scan(&rgba, info.width as usize, info.height as usize);
        if scans.is_empty() {
            for _ in 0..3 {
                scan()?;
            }
        }
        let start = Instant::now();
        let result = scan();
        let ms = start.elapsed().as_secs_f64() * 1000.0;
        let row = match result {
            Ok(texts) => json!({"texts": texts, "ms": [ms]}),
            Err(error) => json!({"error": error, "ms": [ms]}),
        };
        scans.insert(file.to_owned(), row);
    }
    serde_json::to_writer(std::io::stdout().lock(), &scans)?;
    Ok(())
}
