//! zstd compression in pure Rust (`ruzstd`), so the core builds the same way for desktop,
//! phones and the browser. Output is standard zstd frames at roughly level 1.

use std::io::Read;

/// The data isn't a valid zstd frame, or it expands past the limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("damaged or oversized compressed data")]
pub struct DecompressError;

/// Compresses bytes into a zstd frame.
pub fn compress(data: &[u8]) -> Vec<u8> {
    ruzstd::encoding::compress_to_vec(data, ruzstd::encoding::CompressionLevel::Fastest)
}

/// Decompresses a zstd frame, refusing output larger than `max` bytes (compression bombs).
pub fn decompress(data: &[u8], max: usize) -> Result<Vec<u8>, DecompressError> {
    let mut source = data;
    let decoder =
        ruzstd::decoding::StreamingDecoder::new(&mut source).map_err(|_| DecompressError)?;
    let mut out = Vec::new();
    decoder
        .take(max as u64 + 1)
        .read_to_end(&mut out)
        .map_err(|_| DecompressError)?;
    if out.len() > max {
        return Err(DecompressError);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_bomb_limit() {
        let data = vec![b'a'; 100_000];
        let c = compress(&data);
        assert!(c.len() < 1_000);
        assert_eq!(decompress(&c, 100_000).unwrap(), data);
        assert!(decompress(&c, 99_999).is_err(), "over the limit");
        assert!(decompress(b"not zstd", 10).is_err());
        assert_eq!(decompress(&compress(b""), 0).unwrap(), b"");
    }
}
