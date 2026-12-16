use std::collections::HashMap;

pub struct TensorData<'a> {
    pub raw: &'a [u8],
}

impl<'a> TensorData<'a> {
    pub fn to_f32_vec(&self) -> Result<Vec<f32>, String> {
        if !self.raw.len().is_multiple_of(4) {
            return Err("Invalid ONNX float tensor byte length".into());
        }
        Ok(self
            .raw
            .chunks_exact(4)
            .map(|chunk| f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]))
            .collect())
    }
}

pub fn load_initializers(model_bytes: &[u8]) -> Result<HashMap<&str, TensorData<'_>>, String> {
    let mut graph = None;
    let mut pos = 0;
    while pos < model_bytes.len() {
        let (field, wire) = read_tag(model_bytes, &mut pos)?;
        if field == 7 && wire == 2 {
            graph = Some(read_bytes(model_bytes, &mut pos)?);
        } else {
            skip_field(model_bytes, &mut pos, wire)?;
        }
    }
    let graph = graph.ok_or_else(|| "ONNX model is missing its graph".to_owned())?;

    let mut initializers = HashMap::new();
    let mut gpos = 0;
    while gpos < graph.len() {
        let (field, wire) = read_tag(graph, &mut gpos)?;
        if field == 5 && wire == 2 {
            let tensor_bytes = read_bytes(graph, &mut gpos)?;
            if let Some((name, data)) = parse_tensor(tensor_bytes)? {
                initializers.insert(name, data);
            }
        } else {
            skip_field(graph, &mut gpos, wire)?;
        }
    }
    Ok(initializers)
}

fn parse_tensor(buf: &[u8]) -> Result<Option<(&str, TensorData<'_>)>, String> {
    let mut pos = 0;
    let mut dims = Vec::new();
    let mut data_type = 0u64;
    let mut name = None;
    let mut raw = None;

    while pos < buf.len() {
        let (field, wire) = read_tag(buf, &mut pos)?;
        match (field, wire) {
            (1, 0) => dims.push(read_varint(buf, &mut pos)? as usize),
            (1, 2) => {
                let packed = read_bytes(buf, &mut pos)?;
                let mut p = 0;
                while p < packed.len() {
                    dims.push(read_varint(packed, &mut p)? as usize);
                }
            }
            (2, 0) => data_type = read_varint(buf, &mut pos)?,
            (8, 2) => {
                let bytes = read_bytes(buf, &mut pos)?;
                name = Some(
                    std::str::from_utf8(bytes)
                        .map_err(|_| "Invalid UTF-8 in ONNX tensor name".to_owned())?,
                );
            }
            (9, 2) => raw = Some(read_bytes(buf, &mut pos)?),
            _ => skip_field(buf, &mut pos, wire)?,
        }
    }

    if data_type != 1 {
        return Ok(None);
    }
    let name = name.ok_or_else(|| "ONNX initializer is missing its name".to_owned())?;
    let raw = raw.ok_or_else(|| format!("ONNX float initializer {name} has no raw_data"))?;
    let expected = dims
        .iter()
        .try_fold(4usize, |acc, &d| acc.checked_mul(d))
        .ok_or_else(|| format!("ONNX tensor {name} size overflow"))?;
    if raw.len() != expected {
        return Err(format!(
            "ONNX tensor {name} length {} does not match shape {dims:?}",
            raw.len()
        ));
    }
    Ok(Some((name, TensorData { raw })))
}

fn read_tag(buf: &[u8], pos: &mut usize) -> Result<(u32, u8), String> {
    let tag = read_varint(buf, pos)?;
    Ok(((tag >> 3) as u32, (tag & 7) as u8))
}

fn read_varint(buf: &[u8], pos: &mut usize) -> Result<u64, String> {
    let mut value = 0u64;
    let mut shift = 0u32;
    loop {
        let byte = *buf
            .get(*pos)
            .ok_or_else(|| "Unexpected end of ONNX protobuf".to_owned())?;
        *pos += 1;
        value |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Ok(value);
        }
        shift += 7;
        if shift >= 64 {
            return Err("Malformed varint in ONNX protobuf".into());
        }
    }
}

fn read_bytes<'a>(buf: &'a [u8], pos: &mut usize) -> Result<&'a [u8], String> {
    let len = read_varint(buf, pos)? as usize;
    let end = pos
        .checked_add(len)
        .ok_or_else(|| "ONNX field length overflow".to_owned())?;
    let slice = buf
        .get(*pos..end)
        .ok_or_else(|| "Unexpected end of ONNX protobuf field".to_owned())?;
    *pos = end;
    Ok(slice)
}

fn skip_field(buf: &[u8], pos: &mut usize, wire: u8) -> Result<(), String> {
    match wire {
        0 => {
            read_varint(buf, pos)?;
            Ok(())
        }
        1 => advance(buf, pos, 8),
        2 => {
            read_bytes(buf, pos)?;
            Ok(())
        }
        5 => advance(buf, pos, 4),
        _ => Err(format!("Unsupported ONNX wire type {wire}")),
    }
}

fn advance(buf: &[u8], pos: &mut usize, n: usize) -> Result<(), String> {
    let end = pos
        .checked_add(n)
        .filter(|&e| e <= buf.len())
        .ok_or_else(|| "Unexpected end of ONNX protobuf".to_owned())?;
    *pos = end;
    Ok(())
}
