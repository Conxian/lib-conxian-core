//! RFC 6962-style Merkle tree for epoch state compaction.
//!
//! `EpochRootV1` uses distinct domain tags for leaves and internal nodes (so an
//! internal node cannot be reinterpreted as a leaf — the CVE-2012-2459
//! second-preimage class) and **promotion** for an unpaired node (the node moves
//! to the next level unchanged). This differs from the legacy
//! `NexusState::rebuild_tree`, which duplicates the last node; the epoch tree is
//! new and additive.

use super::canonical::{
    put_len_prefixed, put_u64, sha256, Hash32, TAG_EPOCH_EMPTY, TAG_EPOCH_LEAF, TAG_EPOCH_NODE,
};

/// Monotonic epoch index.
pub type EpochId = u64;

/// One step of a Merkle inclusion proof.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProofStep {
    /// The accumulated hash is the left child; the sibling is on the right.
    Left(Hash32),
    /// The accumulated hash is the right child; the sibling is on the left.
    Right(Hash32),
    /// The node was promoted unchanged (no sibling to combine with).
    Promote,
}

/// A Merkle inclusion proof binding a leaf to a root within an epoch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InclusionProof {
    pub epoch: EpochId,
    pub leaf: Hash32,
    pub steps: Vec<ProofStep>,
    pub root: Hash32,
}

/// The tagged root of an empty epoch. Never the all-zero hash.
pub fn epoch_empty_root(epoch: EpochId) -> Hash32 {
    let mut buf = Vec::with_capacity(TAG_EPOCH_EMPTY.len() + 8);
    buf.extend_from_slice(TAG_EPOCH_EMPTY);
    put_u64(&mut buf, epoch);
    sha256(&buf)
}

/// Hash two child nodes with the node domain tag.
pub fn node_hash(left: Hash32, right: Hash32) -> Hash32 {
    let mut buf = Vec::with_capacity(TAG_EPOCH_NODE.len() + 64);
    buf.extend_from_slice(TAG_EPOCH_NODE);
    buf.extend_from_slice(&left);
    buf.extend_from_slice(&right);
    sha256(&buf)
}

/// Hash a leaf with its epoch and the leaf domain tag, so a leaf from epoch 7
/// can never be replayed into epoch 8.
pub fn epoch_leaf_hash(epoch: EpochId, leaf_bytes: &[u8]) -> Hash32 {
    let mut buf = Vec::with_capacity(TAG_EPOCH_LEAF.len() + 8 + 4 + leaf_bytes.len());
    buf.extend_from_slice(TAG_EPOCH_LEAF);
    put_u64(&mut buf, epoch);
    put_len_prefixed(&mut buf, leaf_bytes);
    sha256(&buf)
}

/// Compute the `EpochRootV1` Merkle root. An empty slice yields the all-zero
/// hash; callers use [`epoch_empty_root`] for the tagged empty root.
pub fn merkle_root_v1(leaves: &[Hash32]) -> Hash32 {
    if leaves.is_empty() {
        return Hash32::default();
    }
    let mut level: Vec<Hash32> = leaves.to_vec();
    while level.len() > 1 {
        let mut next = Vec::with_capacity(level.len().div_ceil(2));
        let mut i = 0;
        while i + 1 < level.len() {
            next.push(node_hash(level[i], level[i + 1]));
            i += 2;
        }
        if i < level.len() {
            // Unpaired node is promoted unchanged.
            next.push(level[i]);
        }
        level = next;
    }
    level[0]
}

/// Build an inclusion proof for `leaves[index]`. Returns `None` for an
/// out-of-range index.
pub fn merkle_proof_v1(epoch: EpochId, leaves: &[Hash32], index: usize) -> Option<InclusionProof> {
    if index >= leaves.len() {
        return None;
    }
    let root = merkle_root_v1(leaves);
    let mut level: Vec<Hash32> = leaves.to_vec();
    let mut idx = index;
    let mut steps = Vec::new();

    while level.len() > 1 {
        if idx.is_multiple_of(2) {
            if idx + 1 < level.len() {
                steps.push(ProofStep::Right(level[idx + 1]));
            } else {
                steps.push(ProofStep::Promote);
            }
        } else {
            steps.push(ProofStep::Left(level[idx - 1]));
        }

        let mut next = Vec::with_capacity(level.len().div_ceil(2));
        let mut i = 0;
        while i + 1 < level.len() {
            next.push(node_hash(level[i], level[i + 1]));
            i += 2;
        }
        if i < level.len() {
            next.push(level[i]);
        }
        level = next;
        idx /= 2;
    }

    Some(InclusionProof {
        epoch,
        leaf: leaves[index],
        steps,
        root,
    })
}

/// Verify an inclusion proof for the given epoch.
pub fn verify_inclusion_v1(proof: &InclusionProof, epoch: EpochId) -> bool {
    if proof.epoch != epoch {
        return false;
    }
    let mut h = proof.leaf;
    for step in &proof.steps {
        h = match step {
            ProofStep::Left(sibling) => node_hash(*sibling, h),
            ProofStep::Right(sibling) => node_hash(h, *sibling),
            ProofStep::Promote => h,
        };
    }
    h == proof.root
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h(seed: u8) -> Hash32 {
        let mut buf = [0u8; 32];
        buf[0] = seed;
        buf
    }

    #[test]
    fn empty_root_is_tagged_and_nonzero() {
        let root = epoch_empty_root(0);
        assert_ne!(root, [0u8; 32]);
        assert_ne!(epoch_empty_root(0), epoch_empty_root(1));
    }

    #[test]
    fn single_leaf_root_is_leaf() {
        let a = h(1);
        assert_eq!(merkle_root_v1(&[a]), a);
    }

    #[test]
    fn two_leaves() {
        let a = h(1);
        let b = h(2);
        assert_eq!(merkle_root_v1(&[a, b]), node_hash(a, b));
    }

    #[test]
    fn odd_leaf_is_promoted() {
        let a = h(1);
        let b = h(2);
        let c = h(3);
        // level1 = [H(a,b), c]; root = H(H(a,b), c)
        assert_eq!(merkle_root_v1(&[a, b, c]), node_hash(node_hash(a, b), c));
    }

    #[test]
    fn proof_verifies_for_every_index() {
        let leaves: Vec<Hash32> = (1u8..=7).map(h).collect();
        for i in 0..leaves.len() {
            let proof = merkle_proof_v1(3, &leaves, i).unwrap();
            assert!(verify_inclusion_v1(&proof, 3));
            assert_eq!(proof.root, merkle_root_v1(&leaves));
        }
    }

    #[test]
    fn proof_rejects_wrong_epoch() {
        let leaves: Vec<Hash32> = (1u8..=4).map(h).collect();
        let proof = merkle_proof_v1(7, &leaves, 0).unwrap();
        assert!(!verify_inclusion_v1(&proof, 8));
    }

    #[test]
    fn leaf_domain_separation() {
        // A leaf hashed as an internal node must not collide.
        let a = h(1);
        let b = h(2);
        let leaf = epoch_leaf_hash(1, b"obligation");
        let node = node_hash(a, b);
        assert_ne!(leaf, node);
    }
}
