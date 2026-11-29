//! Jubilee Epoch Compaction & Multilateral Netting Primitive.
//!
//! Pure, dependency-light primitives shared by `conxian-nexus` (open protocol
//! surface, conxian.org) and `conxian-gateway` (commercial routing surface,
//! conxian-labs.com). No I/O, no secrets, no network.
//!
//! - [`canonical`]: byte-stable canonical encoding and domain tags.
//! - [`merkle`]: RFC 6962-style epoch Merkle tree with domain separation.
//! - [`netting`]: deterministic multilateral obligation netting.
//! - [`mandate`]: hard dual-clock TTL with attenuable delegation.
//!
//! See `openspec/changes/2026-11-29-jubilee-epoch-compaction-netting` for the
//! full specification, invariants and edge-case vectors.

pub mod canonical;
pub mod mandate;
pub mod merkle;
pub mod netting;

pub use canonical::{hash_parts, put_len_prefixed, put_u32, put_u64, sha256, Hash32};
pub use mandate::{
    can_delegate, check_ttl, scope_is_subset, Height, Mandate, MandateClock, MandateError,
    MandateScope, MandateState, UnixSeconds, MAX_DELEGATION_DEPTH,
};
pub use merkle::{
    epoch_empty_root, epoch_leaf_hash, merkle_proof_v1, merkle_root_v1, node_hash,
    verify_inclusion_v1, EpochId, InclusionProof, ProofStep,
};
pub use netting::{
    net, netting_digest, CurrencyCode, MinorUnits, NettingError, NettingSet, Obligation, PartyId,
    ResidualObligation,
};
