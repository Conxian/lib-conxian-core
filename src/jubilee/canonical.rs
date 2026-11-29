//! Canonical, byte-stable encoding primitives for the Jubilee primitives.
//!
//! Follows the RFC 8949 §4.2 (deterministic CBOR) philosophy in spirit: every
//! value has exactly one encoding, so hashing the encoding yields a stable
//! digest across implementations. The length-prefixed profile below is the
//! wire form where CBOR is not used.

use sha2::{Digest, Sha256};

/// 32-byte hash output.
pub type Hash32 = [u8; 32];

// RFC 6962-style domain separation: leaves and internal nodes never share a
// prefix, so an internal node can never be reinterpreted as a leaf.
pub const TAG_EPOCH_LEAF: &[u8] = b"CONXIAN-JUBILEE-EPOCH-LEAF/v1";
pub const TAG_EPOCH_NODE: &[u8] = b"CONXIAN-JUBILEE-EPOCH-NODE/v1";
pub const TAG_EPOCH_EMPTY: &[u8] = b"CONXIAN-JUBILEE-EPOCH-EMPTY/v1";
pub const TAG_NETTING_SET: &[u8] = b"CONXIAN-JUBILEE-NETTING-SET/v1";
pub const TAG_MANDATE: &[u8] = b"CONXIAN-JUBILEE-MANDATE/v1";

/// Append a big-endian `u64`.
pub fn put_u64(out: &mut Vec<u8>, value: u64) {
    out.extend_from_slice(&value.to_be_bytes());
}

/// Append a big-endian `u32`.
pub fn put_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_be_bytes());
}

/// Append a length-prefixed byte string (`u32` length, then bytes).
pub fn put_len_prefixed(out: &mut Vec<u8>, bytes: &[u8]) {
    put_u32(out, bytes.len() as u32);
    out.extend_from_slice(bytes);
}

/// SHA-256 over a single byte slice.
pub fn sha256(bytes: &[u8]) -> Hash32 {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher.finalize().into()
}

/// SHA-256 over the concatenation of several byte slices.
pub fn hash_parts(parts: &[&[u8]]) -> Hash32 {
    let mut hasher = Sha256::new();
    for part in parts {
        hasher.update(part);
    }
    hasher.finalize().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn length_prefix_is_unambiguous() {
        // "ab" + "c" must not collide with "a" + "bc".
        let mut x = Vec::new();
        put_len_prefixed(&mut x, b"ab");
        put_len_prefixed(&mut x, b"c");

        let mut y = Vec::new();
        put_len_prefixed(&mut y, b"a");
        put_len_prefixed(&mut y, b"bc");

        assert_ne!(sha256(&x), sha256(&y));
    }

    #[test]
    fn domain_tags_differ() {
        let tags = [
            TAG_EPOCH_LEAF,
            TAG_EPOCH_NODE,
            TAG_EPOCH_EMPTY,
            TAG_NETTING_SET,
            TAG_MANDATE,
        ];
        for i in 0..tags.len() {
            for j in (i + 1)..tags.len() {
                assert_ne!(tags[i], tags[j]);
            }
        }
    }
}
