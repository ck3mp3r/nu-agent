//! Shared fixtures for the read handler test suite.

use super::*;
use crate::types::ToolResultContent;
use agnt_kernel::bus::CancelTx;

// region:    --- Fixtures

/// A probe over a fresh cancel channel nothing publishes on.
pub(super) fn probe() -> CancelProbe {
    CancelProbe::new(&CancelTx::new("test", 8))
}

/// One structured read result, shaped exactly as the handler answers.
pub(super) fn read_payload(
    path: &str,
    content: &str,
    offset: Option<usize>,
    limit: Option<usize>,
    total_lines: usize,
) -> ToolResultContent {
    ToolResultContent::json(serde_json::json!({
        "path": path,
        "content": content,
        "total_lines": total_lines,
        "offset": offset,
        "limit": limit,
        "version": "v1",
    }))
}

/// A PNG header naming `width` x `height` pixels and ending at the start of an
/// empty IDAT chunk: the dimension read stops there, so no pixel data follows.
pub(super) fn png_header(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    append_chunk(&mut bytes, b"IHDR", &ihdr);
    append_chunk(&mut bytes, b"IDAT", &[]);
    bytes
}

// endregion: --- Fixtures

// region:    --- Support

/// One PNG chunk: its length, its type, its data and its CRC over type and
/// data.
fn append_chunk(bytes: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    bytes.extend_from_slice(&(data.len() as u32).to_be_bytes());
    bytes.extend_from_slice(kind);
    bytes.extend_from_slice(data);
    let mut crc_input = kind.to_vec();
    crc_input.extend_from_slice(data);
    bytes.extend_from_slice(&crc32(&crc_input).to_be_bytes());
}

/// The CRC-32 checksum a PNG chunk carries.
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

// endregion: --- Support
