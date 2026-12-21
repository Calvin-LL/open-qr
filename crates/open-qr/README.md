# Open QR for Rust

[Open QR](https://github.com/Calvin-LL/open-qr) generates QR codes as SVG, PNG
or a matrix of modules and scans codes from grayscale or RGBA pixels.
The scanner includes its detection and super-resolution models and runs offline.

```sh
cargo add open-qr
```

## Generate and scan a code

```rust
use open_qr::generate::QrCode;
use open_qr::scan::{RgbaImage, Scanner};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let qr = QrCode::new("Hello from Open QR")?;
    std::fs::write("hello.svg", qr.svg())?;
    std::fs::write("hello.png", qr.to_png(400)?)?;

    let pixels = qr.to_rgba(400)?;
    let scanner = Scanner::load()?;
    let codes = scanner.scan(RgbaImage::new(&pixels, 400, 400)?)?;
    assert_eq!(codes[0].text(), "Hello from Open QR");
    Ok(())
}
```

Reuse the scanner across camera frames. For a grayscale frame, pass a
`GrayImage` instead of an `RgbaImage`.

## Features

The default features are `generate`, `raster`, `text`, `scan`, `metadata` and
`charsets`. For generation alone, use
`cargo add open-qr --no-default-features --features generate,raster,text`.

- `raster` draws codes as PNG or RGBA pixels. Leave it out when SVG is all you need.
- `text` draws the text of SVG center images in the system's fonts.

For scanning alone, use `cargo add open-qr --no-default-features --features scan,metadata,charsets`.

See the [API documentation](https://docs.rs/open-qr) for styling, center
images, encoding options and scan settings.

Licensed under Apache-2.0.
