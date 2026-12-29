#![allow(clippy::unwrap_used, clippy::expect_used)]
//! Spike #509 (E19-S07-T01): verifies chunked streaming decode of gzip, deflate,
//! brotli (`br`), and pure-Rust zstd (`ruzstd`, zero C libraries).

use std::io::{Read, Write};

use brotli::{CompressorWriter, DecompressorWriter};
use flate2::write::{
    DeflateDecoder, DeflateEncoder, GzDecoder, GzEncoder, ZlibDecoder, ZlibEncoder,
};
use flate2::Compression;
use ruzstd::decoding::StreamingDecoder;

const SAMPLE_PAYLOAD: &[u8] = b"Nodra NOJ Test streaming HTTP decoder spike payload: \
    {\"ok\":true,\"numbers\":[1,2,3,4,5],\"unicode\":\"halo-dunia-2026\"}! \
    Repeated text for compression ratio: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa \
    bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb cccccccccccccccccccccccccccccccc.";

/// Adapter that yields at most `max_chunk` bytes per `Read::read` call to simulate
/// fragmented network reads.
struct ChunkedReader<'a> {
    data: &'a [u8],
    pos: usize,
    max_chunk: usize,
}

impl<'a> ChunkedReader<'a> {
    fn new(data: &'a [u8], max_chunk: usize) -> Self {
        Self {
            data,
            pos: 0,
            max_chunk,
        }
    }
}

impl Read for ChunkedReader<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.pos >= self.data.len() {
            return Ok(0);
        }
        let end = (self.pos + self.max_chunk.min(buf.len())).min(self.data.len());
        let n = end - self.pos;
        buf[..n].copy_from_slice(&self.data[self.pos..end]);
        self.pos = end;
        Ok(n)
    }
}

/// Builds a valid RFC 8878 Zstandard frame using raw + RLE blocks (100% pure Rust, no C encoder).
fn encode_rfc8878_zstd_frame(payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    // Magic number: 0xFD2FB528 little-endian
    out.extend_from_slice(&0xFD2F_B528_u32.to_le_bytes());
    // Frame_Header_Descriptor:
    // Single_Segment_Flag = 1 (bit 5), Frame_Content_Size_Flag = 01 (2-byte FCS, bits 7..6 = 0b01)
    // => 0b0110_0000 = 0x60; FCS = (len - 256) when 2-byte flag is used, OR use FCS_Flag = 0b10 (4-byte exact FCS):
    // Single_Segment_Flag = 1 (0x20) | FCS_Flag = 0b10 (0x80) => 0xA0, followed by u32 LE exact content size.
    out.push(0xA0);
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());

    // Emit in 32-byte raw blocks (Block_Type = 0) so multi-block streaming is exercised.
    let chunks: Vec<&[u8]> = if payload.is_empty() {
        vec![&[][..]]
    } else {
        payload.chunks(32).collect()
    };
    for (idx, chunk) in chunks.iter().enumerate() {
        let is_last: u32 = u32::from(idx + 1 == chunks.len());
        let block_type: u32 = 0; // Raw_Block
        let block_size: u32 = chunk.len() as u32;
        let header: u32 = is_last | (block_type << 1) | (block_size << 3);
        let h_bytes = header.to_le_bytes();
        out.extend_from_slice(&h_bytes[..3]);
        out.extend_from_slice(chunk);
    }
    out
}

#[test]
fn streaming_gzip_decode_chunked() {
    let mut enc = GzEncoder::new(Vec::new(), Compression::default());
    enc.write_all(SAMPLE_PAYLOAD).unwrap();
    let compressed = enc.finish().unwrap();

    let mut dec = GzDecoder::new(Vec::new());
    for chunk in compressed.chunks(7) {
        dec.write_all(chunk).unwrap();
    }
    let decoded = dec.finish().unwrap();
    assert_eq!(decoded, SAMPLE_PAYLOAD);
}

#[test]
fn streaming_deflate_zlib_and_raw_decode_chunked() {
    // Zlib-wrapped deflate (RFC 1950, standard HTTP Content-Encoding: deflate)
    let mut zenc = ZlibEncoder::new(Vec::new(), Compression::default());
    zenc.write_all(SAMPLE_PAYLOAD).unwrap();
    let zcompressed = zenc.finish().unwrap();

    let mut zdec = ZlibDecoder::new(Vec::new());
    for chunk in zcompressed.chunks(9) {
        zdec.write_all(chunk).unwrap();
    }
    assert_eq!(zdec.finish().unwrap(), SAMPLE_PAYLOAD);

    // Raw deflate (RFC 1951, fallback for legacy servers)
    let mut renc = DeflateEncoder::new(Vec::new(), Compression::default());
    renc.write_all(SAMPLE_PAYLOAD).unwrap();
    let rcompressed = renc.finish().unwrap();

    let mut rdec = DeflateDecoder::new(Vec::new());
    for chunk in rcompressed.chunks(9) {
        rdec.write_all(chunk).unwrap();
    }
    assert_eq!(rdec.finish().unwrap(), SAMPLE_PAYLOAD);
}

#[test]
fn streaming_brotli_decode_chunked() {
    let mut compressed = Vec::new();
    {
        let mut enc = CompressorWriter::new(&mut compressed, 4096, 5, 22);
        enc.write_all(SAMPLE_PAYLOAD).unwrap();
        enc.flush().unwrap();
    }

    let mut dec = DecompressorWriter::new(Vec::new(), 4096);
    for chunk in compressed.chunks(11) {
        dec.write_all(chunk).unwrap();
    }
    let decoded = dec.into_inner().unwrap();
    assert_eq!(decoded, SAMPLE_PAYLOAD);
}

#[test]
fn streaming_zstd_pure_rust_ruzstd_chunked_and_multiframe() {
    let frame1 = encode_rfc8878_zstd_frame(SAMPLE_PAYLOAD);
    let mut reader = ChunkedReader::new(&frame1, 7);
    let mut decoder = StreamingDecoder::new(&mut reader).unwrap();
    let mut decoded = Vec::new();
    let mut buf = [0_u8; 13];
    loop {
        let n = decoder.read(&mut buf).unwrap();
        if n == 0 {
            break;
        }
        decoded.extend_from_slice(&buf[..n]);
    }
    assert_eq!(decoded, SAMPLE_PAYLOAD);

    // Multi-frame stream (concatenated zstd frames as allowed by RFC 8878 §3.1.1)
    let mut multi = Vec::new();
    multi.extend_from_slice(&encode_rfc8878_zstd_frame(b"frame-one|"));
    multi.extend_from_slice(&encode_rfc8878_zstd_frame(b"frame-two"));

    let mut cursor = ChunkedReader::new(&multi, 5);
    let mut combined = Vec::new();
    while cursor.pos < cursor.data.len() {
        let mut dec = StreamingDecoder::new(&mut cursor).unwrap();
        dec.read_to_end(&mut combined).unwrap();
    }
    assert_eq!(combined, b"frame-one|frame-two");
}
