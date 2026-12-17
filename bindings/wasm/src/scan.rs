use js_sys::{Array, Object, Reflect, Uint8Array, Uint16Array};
use open_qr::scan::{
    Code, Corners, Effort, ErrorCorrectionLevel, Fnc1, GrayImage, Image, RgbaImage, ScanDetails,
    ScanOptions, Scanner, SegmentMode, TextChunk,
};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    type TextDecoder;

    #[wasm_bindgen(constructor, catch)]
    fn new(label: &str) -> Result<TextDecoder, JsValue>;

    #[wasm_bindgen(method, catch)]
    fn decode(this: &TextDecoder, input: &Uint8Array) -> Result<String, JsValue>;
}

fn decode_bytes(bytes: &[u8], charset: &str) -> String {
    if let Some(text) = open_qr::scan::decode_beyond_whatwg(bytes, charset) {
        return text;
    }
    if charset == "utf-8" {
        let content = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes);
        return String::from_utf8_lossy(content).into_owned();
    }
    if let Ok(decoder) = TextDecoder::new(charset) {
        let view = Uint8Array::from(bytes);
        if let Ok(text) = decoder.decode(&view) {
            return text;
        }
    }
    let content = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes);
    String::from_utf8_lossy(content).into_owned()
}

fn decode_chunks(chunks: &[TextChunk]) -> String {
    if chunks.len() == 1 {
        return decode_bytes(&chunks[0].bytes, chunks[0].charset);
    }
    let mut out = String::new();
    for chunk in chunks {
        out.push_str(&decode_bytes(&chunk.bytes, chunk.charset));
    }
    out
}

fn set_prop(target: &Object, key: &str, value: &JsValue) -> Result<(), JsError> {
    Reflect::set(target, &JsValue::from_str(key), value)
        .map(|_| ())
        .map_err(|_| JsError::new("Failed to build scan result object"))
}

fn matrix_to_js(size: u8, data: &JsValue) -> Result<Object, JsError> {
    let matrix = Object::new();
    set_prop(&matrix, "size", &JsValue::from(size))?;
    set_prop(&matrix, "data", data)?;
    Ok(matrix)
}

/// The modes as the generator spells them.
fn mode_name(mode: SegmentMode) -> &'static str {
    match mode {
        SegmentMode::Numeric => "numeric",
        SegmentMode::Alphanumeric => "alphanumeric",
        SegmentMode::Byte => "byte",
        SegmentMode::Kanji => "kanji",
        SegmentMode::Hanzi => "hanzi",
        SegmentMode::Eci => "eci",
        SegmentMode::Fnc1 => "fnc1",
        SegmentMode::StructuredAppend => "structured-append",
    }
}

/// The levels as the generator spells them.
fn level_name(level: ErrorCorrectionLevel) -> &'static str {
    match level {
        ErrorCorrectionLevel::Low => "low",
        ErrorCorrectionLevel::Medium => "medium",
        ErrorCorrectionLevel::Quartile => "quartile",
        ErrorCorrectionLevel::High => "high",
    }
}

fn parse_effort(effort: Option<&str>) -> Result<Effort, JsError> {
    match effort {
        None | Some("high") => Ok(Effort::High),
        Some("medium") => Ok(Effort::Medium),
        Some("low") => Ok(Effort::Low),
        Some(other) => Err(JsError::new(&format!(
            "Invalid scan effort \"{other}\": expected \"low\", \"medium\", or \"high\""
        ))),
    }
}

#[wasm_bindgen]
pub struct BrowserScanner(Scanner);

impl BrowserScanner {
    fn scan_image(
        &self,
        image: Image<'_>,
        effort: Option<&str>,
        details: bool,
    ) -> Result<Array, JsError> {
        let options = ScanOptions {
            effort: parse_effort(effort)?,
        };
        let codes = Array::new();
        for code in self.0.scan_with(image, &options)? {
            codes.push(&code_to_js(&code, details)?.into());
        }
        Ok(codes)
    }
}

#[wasm_bindgen]
impl BrowserScanner {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Result<BrowserScanner, JsError> {
        Ok(Self(Scanner::load()?))
    }

    /// Scans RGBA pixels. `details` adds the segments, the sampled modules
    /// and the role of each module to every code.
    pub fn scan(
        &self,
        rgba: &[u8],
        width: usize,
        height: usize,
        effort: Option<String>,
        details: bool,
    ) -> Result<Array, JsError> {
        let image = RgbaImage::new(rgba, width, height)?;
        self.scan_image(image.into(), effort.as_deref(), details)
    }

    /// Scans an image of 1 byte a pixel. Each row starts `row_stride` bytes
    /// after the one before it, and the last row may stop after its `width`
    /// pixels.
    #[wasm_bindgen(js_name = scanGray)]
    pub fn scan_gray(
        &self,
        gray: &[u8],
        width: usize,
        height: usize,
        row_stride: usize,
        effort: Option<String>,
        details: bool,
    ) -> Result<Array, JsError> {
        let image = GrayImage::with_stride(gray, width, height, row_stride)?;
        self.scan_image(image.into(), effort.as_deref(), details)
    }
}

fn corners_to_js(corners: Corners) -> Result<Object, JsError> {
    let object = Object::new();
    for (key, corner) in [
        ("topLeft", corners.top_left),
        ("topRight", corners.top_right),
        ("bottomRight", corners.bottom_right),
        ("bottomLeft", corners.bottom_left),
    ] {
        let point = Object::new();
        set_prop(&point, "x", &JsValue::from(corner.x))?;
        set_prop(&point, "y", &JsValue::from(corner.y))?;
        set_prop(&object, key, &point.into())?;
    }
    Ok(object)
}

/// What a scan that asked for details adds to a code: the TypeScript
/// `CodeDetails`, without its `imageData`.
fn details_to_js(details: &ScanDetails) -> Result<Object, JsError> {
    let segments = Array::new();
    for segment in &details.segments {
        let item = Object::new();
        let text = decode_bytes(&segment.bytes, segment.charset);
        set_prop(&item, "mode", &JsValue::from_str(mode_name(segment.mode)))?;
        set_prop(&item, "text", &JsValue::from_str(&text))?;
        set_prop(&item, "startBit", &JsValue::from(segment.start_bit as f64))?;
        set_prop(&item, "endBit", &JsValue::from(segment.end_bit as f64))?;
        if let Some(eci) = segment.eci {
            set_prop(&item, "eci", &JsValue::from(eci))?;
        }
        if let Some(indicator) = segment.application_indicator {
            set_prop(&item, "applicationIndicator", &JsValue::from(indicator))?;
        }
        segments.push(&item.into());
    }

    // One byte per module, like the generator's matrix
    let size = details.matrix.size();
    let modules: Vec<u8> = details.matrix.rows().flatten().map(u8::from).collect();
    let modules = Uint8Array::from(modules.as_slice());
    let roles: Vec<u16> = details.roles.iter().map(|role| role.id()).collect();
    let roles = Uint16Array::from(roles.as_slice());

    let object = Object::new();
    set_prop(&object, "segments", &segments.into())?;
    set_prop(
        &object,
        "matrix",
        &matrix_to_js(size, &modules.into())?.into(),
    )?;
    set_prop(
        &object,
        "moduleRoles",
        &matrix_to_js(size, &roles.into())?.into(),
    )?;
    Ok(object)
}

/// A code as the plain object the TypeScript `Code` describes.
fn code_to_js(code: &Code, details: bool) -> Result<Object, JsError> {
    let object = Object::new();
    let text = decode_chunks(code.text_chunks());
    set_prop(&object, "text", &JsValue::from_str(&text))?;
    set_prop(&object, "bytes", &Uint8Array::from(code.bytes()).into())?;
    set_prop(&object, "corners", &corners_to_js(code.corners())?.into())?;
    set_prop(&object, "version", &JsValue::from(code.version()))?;
    set_prop(&object, "maskPattern", &JsValue::from(code.mask_pattern()))?;
    let level = level_name(code.error_correction_level());
    set_prop(&object, "errorCorrectionLevel", &JsValue::from_str(level))?;
    if let Some(structured_append) = code.structured_append() {
        let header = Object::new();
        set_prop(&header, "index", &JsValue::from(structured_append.index))?;
        set_prop(&header, "total", &JsValue::from(structured_append.total))?;
        set_prop(&header, "parity", &JsValue::from(structured_append.parity))?;
        set_prop(&object, "structuredAppend", &header.into())?;
    }
    match code.fnc1() {
        Some(Fnc1::Gs1) => set_prop(&object, "fnc1", &JsValue::from_str("gs1"))?,
        Some(Fnc1::Aim(indicator)) => {
            let aim = Object::new();
            set_prop(&aim, "aim", &JsValue::from(indicator))?;
            set_prop(&object, "fnc1", &aim.into())?;
        }
        None => {}
    }
    if details {
        set_prop(&object, "details", &details_to_js(&code.details())?.into())?;
    }
    Ok(object)
}
