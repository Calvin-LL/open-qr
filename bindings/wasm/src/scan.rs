use js_sys::{Array, Object, Reflect, Uint8Array, Uint16Array};
use oqr::scan::{
    Code, Effort, ScanOptions, Scanner,
    decoder::{Fnc1, TextChunk},
    module_roles,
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
    if let Some(text) = oqr::scan::decode_beyond_whatwg(bytes, charset) {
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

fn build_matrix(dimension: i32, data: &JsValue) -> Result<Object, JsError> {
    let obj = Object::new();
    set_prop(&obj, "dimension", &JsValue::from(dimension))?;
    set_prop(&obj, "data", data)?;
    Ok(obj)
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

#[wasm_bindgen]
impl BrowserScanner {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Result<BrowserScanner, JsError> {
        Scanner::load().map(Self).map_err(|e| JsError::new(&e))
    }

    pub fn scan(
        &self,
        rgba: &[u8],
        width: usize,
        height: usize,
        effort: Option<String>,
    ) -> Result<JsValue, JsError> {
        let options = ScanOptions {
            effort: parse_effort(effort.as_deref())?,
        };
        let codes = self
            .0
            .scan_rgba_with(rgba, width, height, &options)
            .map_err(|e| JsError::new(&e))?;
        to_js(codes)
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
    ) -> Result<JsValue, JsError> {
        let options = ScanOptions {
            effort: parse_effort(effort.as_deref())?,
        };
        if width == 0 || height == 0 {
            return Err(JsError::new(&format!(
                "The image is {width} by {height} pixels"
            )));
        }
        if row_stride < width {
            return Err(JsError::new(&format!(
                "The row stride {row_stride} is shorter than the width {width}"
            )));
        }
        let needed = row_stride
            .checked_mul(height - 1)
            .and_then(|bytes| bytes.checked_add(width));
        if needed.is_none_or(|needed| gray.len() < needed) {
            return Err(JsError::new(&format!(
                "A {width} by {height} grayscale image with row stride {row_stride} needs {} bytes, not {}",
                needed.map_or("too many".to_owned(), |bytes| bytes.to_string()),
                gray.len()
            )));
        }
        let codes = if row_stride == width {
            self.0
                .scan_gray_with(&gray[..width * height], width, height, &options)
        } else {
            self.0
                .scan_gray_strided_with(gray, width, height, row_stride, &options)
        };
        to_js(codes.map_err(|e| JsError::new(&e))?)
    }
}

/// The codes as the array of plain objects the TypeScript `Code` describes,
/// without its `imageData`.
fn to_js(codes: Vec<Code>) -> Result<JsValue, JsError> {
    let results = Array::new_with_length(codes.len() as u32);
    for (i, code) in codes.into_iter().enumerate() {
        let decoded = code.decoded;
        let dimension = 17 + 4 * decoded.qrcode_version;
        let roles = module_roles(&decoded);

        let segments = Array::new_with_length(decoded.segments.len() as u32);
        for (j, s) in decoded.segments.into_iter().enumerate() {
            let seg = Object::new();
            let data = decode_bytes(&s.data, s.charset);
            set_prop(&seg, "data", &JsValue::from_str(&data))?;
            set_prop(&seg, "startIndex", &JsValue::from(s.start as f64))?;
            set_prop(&seg, "endIndex", &JsValue::from(s.end as f64))?;
            set_prop(&seg, "modeName", &JsValue::from_str(s.mode_name))?;
            if let Some(value) = s.value {
                let key = if s.mode_name == "ECI" {
                    "eci"
                } else {
                    "applicationIndicator"
                };
                set_prop(&seg, key, &JsValue::from(value))?;
            }
            segments.set(j as u32, seg.into());
        }

        let points = Array::new_with_length(4);
        for (j, (x, y)) in code.corners.into_iter().enumerate() {
            let pair = Array::new_with_length(2);
            pair.set(0, JsValue::from(x));
            pair.set(1, JsValue::from(y));
            points.set(j as u32, pair.into());
        }

        let bit_data = Uint8Array::from(decoded.packed_bits.as_slice());
        let bit_matrix = build_matrix(dimension, &bit_data.into())?;

        let role_data = Uint16Array::from(roles.as_slice());
        let module_roles_obj = build_matrix(dimension, &role_data.into())?;

        let text = decode_chunks(&decoded.text_chunks);
        let item = Object::new();
        set_prop(&item, "text", &JsValue::from_str(&text))?;
        set_prop(
            &item,
            "bytes",
            &Uint8Array::from(decoded.text.as_slice()).into(),
        )?;
        set_prop(&item, "version", &JsValue::from(decoded.qrcode_version))?;
        set_prop(&item, "mask", &JsValue::from(decoded.mask))?;
        set_prop(
            &item,
            "errorCorrectionLevel",
            &JsValue::from_str(&decoded.ec_level),
        )?;
        if let Some(structured_append) = decoded.structured_append {
            let header = Object::new();
            set_prop(&header, "index", &JsValue::from(structured_append.index))?;
            set_prop(&header, "total", &JsValue::from(structured_append.total))?;
            set_prop(&header, "parity", &JsValue::from(structured_append.parity))?;
            set_prop(&item, "structuredAppend", &header.into())?;
        }
        match decoded.fnc1 {
            Some(Fnc1::Gs1) => set_prop(&item, "fnc1", &JsValue::from_str("gs1"))?,
            Some(Fnc1::Aim(indicator)) => {
                let aim = Object::new();
                set_prop(&aim, "aim", &JsValue::from(indicator))?;
                set_prop(&item, "fnc1", &aim.into())?;
            }
            None => {}
        }
        set_prop(&item, "segments", &segments.into())?;
        set_prop(&item, "corners", &points.into())?;
        set_prop(&item, "bitMatrix", &bit_matrix.into())?;
        set_prop(&item, "moduleRoles", &module_roles_obj.into())?;

        results.set(i as u32, item.into());
    }
    Ok(results.into())
}
