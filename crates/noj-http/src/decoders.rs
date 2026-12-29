//! Multi-stage reverse `Content-Encoding` streaming decoder (#510).
//! Supports `gzip` (`x-gzip`), `deflate` (zlib + raw fallback), `br`, and pure-Rust `zstd`.

use std::io::{Cursor, Read, Write};

use brotli::DecompressorWriter;
use bytes::Bytes;
use flate2::write::{DeflateDecoder, GzDecoder, ZlibDecoder};
use noj_core::api::HttpTransportError;
use ruzstd::decoding::StreamingDecoder;

const ZSTD_READ_BUF: usize = 16 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Encoding {
    Gzip,
    Deflate,
    Brotli,
    Zstd,
}

enum DeflateState {
    /// Waiting for up to 2 bytes to detect RFC 1950 zlib header vs raw RFC 1951 deflate.
    Detecting(Vec<u8>),
    Zlib(Box<ZlibDecoder<Vec<u8>>>),
    Raw(Box<DeflateDecoder<Vec<u8>>>),
}

enum Stage {
    Gzip(Box<GzDecoder<Vec<u8>>>),
    Deflate(DeflateState),
    Brotli(Box<DecompressorWriter<Vec<u8>>>),
    // ponytail: buffers compressed zstd bytes until finish() to support arbitrary
    // chunk boundaries and multi-frame RFC 8878 streams via ruzstd::StreamingDecoder;
    // switch to incremental ruzstd::FrameDecoder if huge zstd streaming responses matter.
    Zstd(Vec<u8>),
}

impl Stage {
    fn new(enc: Encoding) -> Self {
        match enc {
            Encoding::Gzip => Self::Gzip(Box::new(GzDecoder::new(Vec::new()))),
            Encoding::Deflate => Self::Deflate(DeflateState::Detecting(Vec::with_capacity(2))),
            Encoding::Brotli => Self::Brotli(Box::new(DecompressorWriter::new(Vec::new(), 4096))),
            Encoding::Zstd => Self::Zstd(Vec::new()),
        }
    }

    fn push(&mut self, input: &[u8]) -> Result<Vec<u8>, HttpTransportError> {
        if input.is_empty() {
            return Ok(Vec::new());
        }
        match self {
            Self::Gzip(dec) => {
                dec.write_all(input)
                    .map_err(|e| HttpTransportError::Protocol(format!("gzip decode error: {e}")))?;
                Ok(std::mem::take(dec.get_mut()))
            }
            Self::Deflate(state) => push_deflate(state, input),
            Self::Brotli(dec) => {
                dec.write_all(input).map_err(|e| {
                    HttpTransportError::Protocol(format!("brotli decode error: {e}"))
                })?;
                Ok(std::mem::take(dec.get_mut()))
            }
            Self::Zstd(buf) => {
                buf.extend_from_slice(input);
                Ok(Vec::new())
            }
        }
    }

    fn finish(self) -> Result<Vec<u8>, HttpTransportError> {
        match self {
            Self::Gzip(dec) => dec
                .finish()
                .map_err(|e| HttpTransportError::Protocol(format!("gzip finish error: {e}"))),
            Self::Deflate(state) => finish_deflate(state),
            Self::Brotli(mut dec) => {
                dec.flush().map_err(|e| {
                    HttpTransportError::Protocol(format!("brotli flush error: {e}"))
                })?;
                dec.into_inner()
                    .map_err(|_| HttpTransportError::Protocol("brotli finish error".into()))
            }
            Self::Zstd(buf) => decode_zstd_frames(&buf),
        }
    }
}

fn is_valid_zlib_header(cmf: u8, flg: u8) -> bool {
    (cmf & 0x0F) == 8 && ((u16::from(cmf) << 8) | u16::from(flg)) % 31 == 0
}

fn push_deflate(state: &mut DeflateState, input: &[u8]) -> Result<Vec<u8>, HttpTransportError> {
    match state {
        DeflateState::Detecting(pending) => {
            pending.extend_from_slice(input);
            if pending.len() < 2 {
                return Ok(Vec::new());
            }
            let bytes = std::mem::take(pending);
            if is_valid_zlib_header(bytes[0], bytes[1]) {
                let mut dec = Box::new(ZlibDecoder::new(Vec::new()));
                dec.write_all(&bytes).map_err(|e| {
                    HttpTransportError::Protocol(format!("deflate(zlib) decode error: {e}"))
                })?;
                let out = std::mem::take(dec.get_mut());
                *state = DeflateState::Zlib(dec);
                Ok(out)
            } else {
                let mut dec = Box::new(DeflateDecoder::new(Vec::new()));
                dec.write_all(&bytes).map_err(|e| {
                    HttpTransportError::Protocol(format!("deflate(raw) decode error: {e}"))
                })?;
                let out = std::mem::take(dec.get_mut());
                *state = DeflateState::Raw(dec);
                Ok(out)
            }
        }
        DeflateState::Zlib(dec) => {
            dec.write_all(input).map_err(|e| {
                HttpTransportError::Protocol(format!("deflate(zlib) decode error: {e}"))
            })?;
            Ok(std::mem::take(dec.get_mut()))
        }
        DeflateState::Raw(dec) => {
            dec.write_all(input).map_err(|e| {
                HttpTransportError::Protocol(format!("deflate(raw) decode error: {e}"))
            })?;
            Ok(std::mem::take(dec.get_mut()))
        }
    }
}

fn finish_deflate(state: DeflateState) -> Result<Vec<u8>, HttpTransportError> {
    match state {
        DeflateState::Detecting(pending) => {
            if pending.is_empty() {
                return Ok(Vec::new());
            }
            let mut dec = DeflateDecoder::new(Vec::new());
            dec.write_all(&pending)
                .map_err(|e| HttpTransportError::Protocol(format!("deflate decode error: {e}")))?;
            dec.finish()
                .map_err(|e| HttpTransportError::Protocol(format!("deflate finish error: {e}")))
        }
        DeflateState::Zlib(dec) => dec
            .finish()
            .map_err(|e| HttpTransportError::Protocol(format!("deflate(zlib) finish error: {e}"))),
        DeflateState::Raw(dec) => dec
            .finish()
            .map_err(|e| HttpTransportError::Protocol(format!("deflate(raw) finish error: {e}"))),
    }
}

fn decode_zstd_frames(data: &[u8]) -> Result<Vec<u8>, HttpTransportError> {
    if data.is_empty() {
        return Ok(Vec::new());
    }
    let mut cursor = Cursor::new(data);
    let mut out = Vec::new();
    let mut tmp = [0u8; ZSTD_READ_BUF];
    while (cursor.position() as usize) < data.len() {
        let mut dec = StreamingDecoder::new(&mut cursor)
            .map_err(|e| HttpTransportError::Protocol(format!("zstd header error: {e}")))?;
        loop {
            let n = dec
                .read(&mut tmp)
                .map_err(|e| HttpTransportError::Protocol(format!("zstd decode error: {e}")))?;
            if n == 0 {
                break;
            }
            out.extend_from_slice(&tmp[..n]);
        }
    }
    Ok(out)
}

/// Parses `Content-Encoding` headers in reverse application order (outermost first).
fn parse_encodings(headers: &[(String, String)]) -> Result<Vec<Encoding>, HttpTransportError> {
    let mut encodings = Vec::new();
    for (k, v) in headers {
        if !k.eq_ignore_ascii_case("content-encoding") {
            continue;
        }
        for token in v.split(',') {
            let t = token.trim();
            if t.is_empty() || t.eq_ignore_ascii_case("identity") {
                continue;
            }
            if t.eq_ignore_ascii_case("gzip") || t.eq_ignore_ascii_case("x-gzip") {
                encodings.push(Encoding::Gzip);
            } else if t.eq_ignore_ascii_case("deflate") {
                encodings.push(Encoding::Deflate);
            } else if t.eq_ignore_ascii_case("br") {
                encodings.push(Encoding::Brotli);
            } else if t.eq_ignore_ascii_case("zstd") {
                encodings.push(Encoding::Zstd);
            } else {
                return Err(HttpTransportError::Protocol(format!(
                    "unsupported Content-Encoding: {t}"
                )));
            }
        }
    }
    // Reverse so outermost encoding is decoded first.
    encodings.reverse();
    Ok(encodings)
}

/// Streaming multi-stage response body decoder tracking wire vs decoded byte counts.
pub struct DecoderPipeline {
    stages: Vec<Stage>,
    wire_body_bytes: u64,
    decoded_body_bytes: u64,
    had_wire_input: bool,
}

impl DecoderPipeline {
    /// Builds a decoder pipeline from response headers. When `decompress == false`,
    /// creates a zero-stage passthrough pipeline.
    pub fn from_headers(
        headers: &[(String, String)],
        decompress: bool,
    ) -> Result<Self, HttpTransportError> {
        let stages = if decompress {
            parse_encodings(headers)?
                .into_iter()
                .map(Stage::new)
                .collect()
        } else {
            Vec::new()
        };
        Ok(Self {
            stages,
            wire_body_bytes: 0,
            decoded_body_bytes: 0,
            had_wire_input: false,
        })
    }

    /// Feeds a wire body chunk through all stages and returns any decoded bytes ready now.
    pub fn push(&mut self, wire_chunk: &[u8]) -> Result<Option<Bytes>, HttpTransportError> {
        if wire_chunk.is_empty() {
            return Ok(None);
        }
        self.had_wire_input = true;
        self.wire_body_bytes = self.wire_body_bytes.saturating_add(wire_chunk.len() as u64);

        if self.stages.is_empty() {
            self.decoded_body_bytes = self
                .decoded_body_bytes
                .saturating_add(wire_chunk.len() as u64);
            return Ok(Some(Bytes::copy_from_slice(wire_chunk)));
        }

        let mut data = wire_chunk.to_vec();
        for stage in &mut self.stages {
            if data.is_empty() {
                break;
            }
            data = stage.push(&data)?;
        }

        if data.is_empty() {
            Ok(None)
        } else {
            self.decoded_body_bytes = self.decoded_body_bytes.saturating_add(data.len() as u64);
            Ok(Some(Bytes::from(data)))
        }
    }

    /// Finalizes all stages in order and returns any trailing decoded bytes.
    pub fn finish(mut self) -> Result<(Option<Bytes>, u64, u64), HttpTransportError> {
        if self.stages.is_empty() || !self.had_wire_input {
            return Ok((None, self.wire_body_bytes, self.decoded_body_bytes));
        }

        let mut stages = std::mem::take(&mut self.stages);
        let mut carry: Vec<u8> = Vec::new();
        let mut idx = 0;

        while idx < stages.len() {
            let stage = stages.remove(idx);
            let mut flushed = stage.finish()?;
            if !carry.is_empty() {
                carry.extend_from_slice(&flushed);
                flushed = std::mem::take(&mut carry);
            }
            // Push flushed output through all remaining downstream stages.
            let mut next_data = flushed;
            for downstream in &mut stages {
                if next_data.is_empty() {
                    break;
                }
                next_data = downstream.push(&next_data)?;
            }
            if !next_data.is_empty() {
                carry.extend_from_slice(&next_data);
            }
            // idx stays 0 because we removed element 0.
            let _ = &mut idx;
        }

        let final_chunk = if carry.is_empty() {
            None
        } else {
            self.decoded_body_bytes = self.decoded_body_bytes.saturating_add(carry.len() as u64);
            Some(Bytes::from(carry))
        };

        Ok((final_chunk, self.wire_body_bytes, self.decoded_body_bytes))
    }

    pub fn wire_body_bytes(&self) -> u64 {
        self.wire_body_bytes
    }

    pub fn decoded_body_bytes(&self) -> u64 {
        self.decoded_body_bytes
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use brotli::CompressorWriter;
    use flate2::write::GzEncoder;
    use flate2::Compression;

    use super::*;

    #[test]
    fn multi_stage_reverse_content_encoding_gzip_then_br() {
        let payload = b"hello multi-stage gzip + brotli decoding!";
        let mut gz = GzEncoder::new(Vec::new(), Compression::default());
        gz.write_all(payload).unwrap();
        let gzipped = gz.finish().unwrap();

        let mut br_out = Vec::new();
        {
            let mut br = CompressorWriter::new(&mut br_out, 4096, 4, 22);
            br.write_all(&gzipped).unwrap();
            br.flush().unwrap();
        }

        let headers = vec![("Content-Encoding".to_owned(), "gzip, br".to_owned())];
        let mut pipe = DecoderPipeline::from_headers(&headers, true).unwrap();
        let mut out = Vec::new();
        for chunk in br_out.chunks(5) {
            if let Some(c) = pipe.push(chunk).unwrap() {
                out.extend_from_slice(&c);
            }
        }
        let (tail, wire, decoded) = pipe.finish().unwrap();
        if let Some(c) = tail {
            out.extend_from_slice(&c);
        }
        assert_eq!(out, payload);
        assert_eq!(wire, br_out.len() as u64);
        assert_eq!(decoded, payload.len() as u64);
    }
}
