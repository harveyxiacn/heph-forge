//! Independent GLB parsing helpers shared by integration tests.
//! These do not reuse the crate's exporter internals.

#![allow(dead_code)]

use serde_json::Value;

pub const GLB_MAGIC: &[u8; 4] = b"glTF";
pub const CHUNK_JSON: u32 = 0x4E4F_534A;
pub const CHUNK_BIN: u32 = 0x004E_4942;
pub const TARGET_ARRAY_BUFFER: u64 = 34962;
pub const TARGET_ELEMENT_ARRAY_BUFFER: u64 = 34963;

/// A strictly parsed GLB container.
pub struct ParsedGlb {
    pub json: Value,
    pub bin: Vec<u8>,
    pub json_len: usize,
    pub bin_len: usize,
}

fn u32_at(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

impl ParsedGlb {
    /// Parses and checks the binary container: header, chunk types, 4-byte
    /// alignment, padding bytes and total length.
    pub fn parse(bytes: &[u8]) -> Self {
        assert!(bytes.len() >= 20, "GLB too short: {}", bytes.len());
        assert_eq!(&bytes[0..4], GLB_MAGIC, "bad magic");
        assert_eq!(u32_at(bytes, 4), 2, "GLB container version must be 2");
        assert_eq!(
            u32_at(bytes, 8) as usize,
            bytes.len(),
            "header total length must equal file length"
        );
        assert!(
            bytes.len().is_multiple_of(4),
            "GLB total length must be 4-byte aligned"
        );

        let json_len = u32_at(bytes, 12) as usize;
        assert!(
            json_len.is_multiple_of(4),
            "JSON chunk must be 4-byte aligned"
        );
        assert_eq!(u32_at(bytes, 16), CHUNK_JSON, "first chunk must be JSON");
        assert!(json_len >= 2);
        let json_start = 20;
        let json_end = json_start + json_len;
        assert!(json_end + 8 <= bytes.len(), "JSON chunk overruns file");
        let json_bytes = &bytes[json_start..json_end];
        let json: Value = serde_json::from_slice(json_bytes).expect("JSON chunk must parse");
        let compact = serde_json::to_vec(&json).unwrap();
        assert!(
            json_bytes[compact.len()..].iter().all(|&b| b == b' '),
            "JSON chunk padding must be spaces"
        );
        assert!(
            compact.len() <= json_len && json_len - compact.len() < 4,
            "JSON padding must be minimal (< 4 bytes)"
        );

        let bin_len = u32_at(bytes, json_end) as usize;
        assert!(
            bin_len.is_multiple_of(4),
            "BIN chunk must be 4-byte aligned"
        );
        assert_eq!(
            u32_at(bytes, json_end + 4),
            CHUNK_BIN,
            "second chunk must be BIN"
        );
        let bin_start = json_end + 8;
        assert_eq!(bin_start + bin_len, bytes.len(), "BIN chunk must end file");
        let bin = bytes[bin_start..].to_vec();
        assert!(bin_len >= 4);

        let declared = json["buffers"][0]["byteLength"].as_u64().unwrap() as usize;
        assert!(
            declared > 0 && declared <= bin_len,
            "buffer must fit in BIN chunk"
        );

        Self {
            json,
            bin,
            json_len,
            bin_len,
        }
    }

    fn accessor(&self, index: usize) -> &Value {
        &self.json["accessors"][index]
    }

    fn view_range(&self, accessor_index: usize) -> (usize, usize, usize, usize, &Value) {
        let acc = self.accessor(accessor_index);
        let view_index = acc["bufferView"].as_u64().expect("bufferView") as usize;
        let view = &self.json["bufferViews"][view_index];
        assert_eq!(view["buffer"].as_u64().unwrap(), 0);
        let view_offset = view["byteOffset"].as_u64().unwrap() as usize;
        let view_len = view["byteLength"].as_u64().unwrap() as usize;
        let buffer_len = self.json["buffers"][0]["byteLength"].as_u64().unwrap() as usize;
        assert!(view_len > 0);
        assert!(
            view_offset + view_len <= buffer_len,
            "bufferView {view_index} exceeds declared buffer"
        );
        assert!(
            view_offset + view_len <= self.bin.len(),
            "bufferView {view_index} exceeds BIN chunk"
        );
        let acc_offset = acc.get("byteOffset").and_then(Value::as_u64).unwrap_or(0) as usize;
        let count = acc["count"].as_u64().expect("accessor.count") as usize;
        let comps = match acc["type"].as_str().expect("accessor.type") {
            "SCALAR" => 1,
            "VEC2" => 2,
            "VEC3" => 3,
            "VEC4" => 4,
            other => panic!("unexpected accessor type {other}"),
        };
        let comp_size = match acc["componentType"].as_u64().expect("componentType") {
            5126 | 5125 => 4,
            5123 => 2,
            5121 => 1,
            other => panic!("unexpected componentType {other}"),
        };
        let element = comps * comp_size;
        let stride = view
            .get("byteStride")
            .and_then(Value::as_u64)
            .map(|v| v as usize)
            .unwrap_or(element);
        assert!(count > 0, "accessor {accessor_index} has count 0");
        assert!(stride >= element, "byteStride smaller than element");
        assert!(
            acc_offset + stride * (count - 1) + element <= view_len,
            "accessor {accessor_index} data exceeds bufferView"
        );
        assert!(
            (view_offset + acc_offset).is_multiple_of(comp_size),
            "accessor {accessor_index} is misaligned"
        );
        (view_offset, acc_offset, count, stride, view)
    }

    /// Reads a float accessor (`componentType` 5126) with the expected glTF
    /// type string and bufferView target.
    pub fn read_f32(&self, accessor_index: usize, expected_type: &str) -> Vec<Vec<f32>> {
        let acc = self.accessor(accessor_index);
        assert_eq!(acc["componentType"].as_u64().unwrap(), 5126);
        assert_eq!(acc["type"].as_str().unwrap(), expected_type);
        let comps = match expected_type {
            "SCALAR" => 1,
            "VEC2" => 2,
            "VEC3" => 3,
            _ => panic!("unsupported type {expected_type}"),
        };
        let (view_offset, acc_offset, count, stride, view) = self.view_range(accessor_index);
        assert_eq!(view["target"].as_u64().unwrap(), TARGET_ARRAY_BUFFER);
        let base = view_offset + acc_offset;
        let mut out = Vec::with_capacity(count);
        for i in 0..count {
            let start = base + i * stride;
            let mut row = Vec::with_capacity(comps);
            for c in 0..comps {
                let off = start + c * 4;
                let v = f32::from_le_bytes([
                    self.bin[off],
                    self.bin[off + 1],
                    self.bin[off + 2],
                    self.bin[off + 3],
                ]);
                assert!(
                    v.is_finite(),
                    "non-finite float in accessor {accessor_index}"
                );
                row.push(v);
            }
            out.push(row);
        }
        out
    }

    /// Reads an unsigned 32-bit scalar index accessor (`componentType` 5125).
    pub fn read_indices(&self, accessor_index: usize) -> Vec<u32> {
        let acc = self.accessor(accessor_index);
        assert_eq!(acc["componentType"].as_u64().unwrap(), 5125);
        assert_eq!(acc["type"].as_str().unwrap(), "SCALAR");
        let (view_offset, acc_offset, count, stride, view) = self.view_range(accessor_index);
        assert_eq!(
            view["target"].as_u64().unwrap(),
            TARGET_ELEMENT_ARRAY_BUFFER
        );
        assert!(
            view.get("byteStride").is_none(),
            "index views must not set byteStride"
        );
        let base = view_offset + acc_offset;
        let mut out = Vec::with_capacity(count);
        for i in 0..count {
            let off = base + i * stride;
            out.push(u32_at(&self.bin, off));
        }
        out
    }

    /// Number of meshes in the document.
    pub fn mesh_count(&self) -> usize {
        self.json["meshes"].as_array().unwrap().len()
    }
}

/// Reads a nested JSON number as `f32`.
pub fn f32_at(v: &Value, path: &[&str]) -> f32 {
    let mut cur = v;
    for key in path {
        cur = &cur[*key];
    }
    cur.as_f64()
        .unwrap_or_else(|| panic!("missing {}", path.join("."))) as f32
}
