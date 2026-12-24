//! Lowercase hex encoding for digests.
//!
//! sha2 0.11 returns a digest type without a `LowerHex` impl. The strings
//! built here end up in plan revisions, manifests and document lock file
//! names, so the encoding must stay byte-identical across versions.

use std::fmt::Write;

/// Encode `bytes` as lowercase hex, two digits per byte.
pub fn hex_lower(bytes: impl AsRef<[u8]>) -> String {
    let bytes = bytes.as_ref();
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(out, "{byte:02x}").expect("writing to a String cannot fail");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::hex_lower;
    use sha2::{Digest, Sha256};

    #[test]
    fn keeps_leading_zeros() {
        assert_eq!(hex_lower([0x00, 0x0f, 0xa0, 0xff]), "000fa0ff");
    }

    #[test]
    fn encodes_the_known_sha256_vector() {
        assert_eq!(
            hex_lower(Sha256::digest(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
