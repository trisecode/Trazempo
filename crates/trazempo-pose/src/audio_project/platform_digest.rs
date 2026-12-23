//! macOS uses the SHA-256 implementation supplied by CommonCrypto in libSystem.

use std::{ffi::c_void, io};

pub(super) const SHA256_PROVIDER: &str = "CommonCrypto";

unsafe extern "C" {
    // CommonCrypto/CommonDigest.h: CC_LONG is uint32_t, not size_t.
    fn CC_SHA256(data: *const c_void, len: u32, digest: *mut u8) -> *mut u8;
}

pub(super) fn matches_sha256(bytes: &[u8], digest: &str) -> io::Result<bool> {
    // Prepared WAVs are already bounded to 128 MiB. Keep the conversion checked
    // so a future limit change cannot silently hash only a prefix.
    let len = u32::try_from(bytes.len())
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?;
    let mut actual = [0u8; 32];
    // SAFETY: `bytes` contains `len` readable bytes, and `actual` is a separate
    // writable 32-byte buffer (CC_SHA256_DIGEST_LENGTH). Neither pointer is retained.
    let result = unsafe { CC_SHA256(bytes.as_ptr().cast(), len, actual.as_mut_ptr()) };
    if result.is_null() {
        return Err(io::Error::other("CC_SHA256 failed"));
    }
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut hex = [0; 64];
    for (byte, pair) in actual.into_iter().zip(hex.chunks_exact_mut(2)) {
        pair.copy_from_slice(&[HEX[usize::from(byte >> 4)], HEX[usize::from(byte & 0xf)]]);
    }
    Ok(hex == digest.as_bytes())
}
