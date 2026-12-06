use crate::control_model::{Chain, ChainFamily, TrustTier};
use serde::{Deserialize, Serialize};

/// Typed failure returned when an adapter cannot establish authoritative state.
///
/// `Ok(true)` is reserved for a verifier that has actually checked the supplied
/// evidence. Structural checks and static roots must use one of these errors
/// instead of presenting an observation as verified state.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StateProofError {
    /// The caller supplied an empty or otherwise malformed proof input.
    MalformedInput(String),
    /// A real verifier rejected otherwise well-formed evidence.
    VerificationFailed,
    /// Core has no audited verifier for this chain/proof surface.
    Unsupported { chain: String },
    /// A verified source for the requested state root is not available.
    Unavailable { chain: String },
}

impl std::fmt::Display for StateProofError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MalformedInput(reason) => write!(f, "malformed state proof input: {reason}"),
            Self::VerificationFailed => write!(f, "state proof verification failed"),
            Self::Unsupported { chain } => {
                write!(f, "state proof verification is unsupported for {chain}")
            }
            Self::Unavailable { chain } => {
                write!(f, "verified state root is unavailable for {chain}")
            }
        }
    }
}

impl std::error::Error for StateProofError {}

pub(crate) fn reject_unverified_state_proof(
    chain: &str,
    state_root: &str,
    proof: &str,
) -> Result<bool, StateProofError> {
    if state_root.trim().is_empty() {
        return Err(StateProofError::MalformedInput(
            "state root must not be empty".to_string(),
        ));
    }
    if proof.trim().is_empty() {
        return Err(StateProofError::MalformedInput(
            "proof must not be empty".to_string(),
        ));
    }

    Err(StateProofError::Unsupported {
        chain: chain.to_string(),
    })
}

pub(crate) fn unavailable_state_root(chain: &str) -> Result<String, StateProofError> {
    Err(StateProofError::Unavailable {
        chain: chain.to_string(),
    })
}

fn is_base58_char(c: char) -> bool {
    c.is_ascii_alphanumeric() && !matches!(c, '0' | 'O' | 'I' | 'l')
}

fn decode_base58_len(address: &str) -> Option<usize> {
    bitcoin::base58::decode(address)
        .ok()
        .map(|bytes| bytes.len())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TxParams {
    pub amount_sats: u64,
    pub destination: String,
    pub data: Option<Vec<u8>>,
}

/// CXIP-21: Universal interface for chain-specific orchestration.
/// This trait allows the Vault SDK to support multiple ecosystems with uniform risk enforcement.
pub trait UniversalChainAdapter {
    /// Returns the chain family (e.g., Bitcoin, EVM).
    fn family(&self) -> ChainFamily;

    /// Returns the specific chain identifier.
    fn chain(&self) -> Chain;

    /// Validates an address for the target chain.
    fn validate_address(&self, address: &str) -> Result<(), String>;

    /// Estimates the fee for a transaction.
    fn estimate_fee(&self, tx_params: &TxParams) -> Result<u64, String>;

    /// Returns the trust tier of the chain's bridge/messaging lane.
    fn trust_tier(&self) -> TrustTier;

    /// Verifies a state proof for the chain (e.g., light client or ZK proof).
    fn verify_state_proof(&self, state_root: &str, proof: &str) -> Result<bool, StateProofError>;

    /// Retrieves the current state root from a verified source.
    fn get_state_root(&self) -> Result<String, StateProofError>;
}

/// Adapter for the Bitcoin network, providing native UTXO-based support.
pub struct BitcoinAdapter;

impl UniversalChainAdapter for BitcoinAdapter {
    fn family(&self) -> ChainFamily {
        ChainFamily::BitcoinUtxo
    }

    fn chain(&self) -> Chain {
        Chain::Bitcoin
    }

    fn validate_address(&self, address: &str) -> Result<(), String> {
        let bech32 = (address.starts_with("bc1")
            || address.starts_with("tb1")
            || address.starts_with("bcrt1"))
            && (8..=90).contains(&address.len())
            && address
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
        let base58 = (address.starts_with('1') || address.starts_with('3'))
            && (26..=35).contains(&address.len())
            && address.chars().all(is_base58_char);
        if bech32 || base58 {
            Ok(())
        } else {
            Err("Invalid Bitcoin address".to_string())
        }
    }

    fn estimate_fee(&self, tx_params: &TxParams) -> Result<u64, String> {
        let base_fee = 1000u64;
        let data_weight = tx_params.data.as_ref().map(|d| d.len() as u64).unwrap_or(0);
        Ok(base_fee + (data_weight * 10))
    }

    fn trust_tier(&self) -> TrustTier {
        TrustTier::Strict
    }

    fn verify_state_proof(&self, state_root: &str, proof: &str) -> Result<bool, StateProofError> {
        reject_unverified_state_proof("bitcoin", state_root, proof)
    }

    fn get_state_root(&self) -> Result<String, StateProofError> {
        unavailable_state_root("bitcoin")
    }
}

/// Adapter for EVM-compatible networks (Ethereum, Base, etc.).
pub struct EvmAdapter {
    pub chain: Chain,
}

impl UniversalChainAdapter for EvmAdapter {
    fn family(&self) -> ChainFamily {
        ChainFamily::Evm
    }

    fn chain(&self) -> Chain {
        self.chain.clone()
    }

    fn validate_address(&self, address: &str) -> Result<(), String> {
        if address.starts_with("0x") && address.len() == 42 {
            Ok(())
        } else {
            Err("Invalid EVM address".to_string())
        }
    }

    fn estimate_fee(&self, tx_params: &TxParams) -> Result<u64, String> {
        let base_gas = 21000u64;
        let data_gas = tx_params
            .data
            .as_ref()
            .map(|d| d.len() as u64 * 16)
            .unwrap_or(0);
        Ok(base_gas + data_gas)
    }

    fn trust_tier(&self) -> TrustTier {
        TrustTier::Managed
    }

    fn verify_state_proof(&self, state_root: &str, proof: &str) -> Result<bool, StateProofError> {
        reject_unverified_state_proof("evm", state_root, proof)
    }

    fn get_state_root(&self) -> Result<String, StateProofError> {
        unavailable_state_root("evm")
    }
}

/// Adapter for Cosmos-based networks using IBC for trust-minimized communication.
pub struct CosmosAdapter {
    pub chain: Chain,
}

impl UniversalChainAdapter for CosmosAdapter {
    fn family(&self) -> ChainFamily {
        ChainFamily::CosmosIbc
    }

    fn chain(&self) -> Chain {
        self.chain.clone()
    }

    fn validate_address(&self, address: &str) -> Result<(), String> {
        let Some((hrp, data)) = address.split_once('1') else {
            return Err("Invalid Cosmos/IBC address: must be bech32".to_string());
        };
        let valid = !hrp.is_empty()
            && hrp.chars().all(|c| c.is_ascii_lowercase())
            && data.len() >= 6
            && address.len() <= 90
            && data
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
        if valid {
            Ok(())
        } else {
            Err("Invalid Cosmos/IBC address: must be bech32 with valid prefix".to_string())
        }
    }

    fn estimate_fee(&self, tx_params: &TxParams) -> Result<u64, String> {
        let ibc_fixed_cost = 1000u64;
        let data_cost = tx_params
            .data
            .as_ref()
            .map(|d| d.len() as u64 * 5)
            .unwrap_or(0);
        Ok(ibc_fixed_cost + data_cost)
    }

    fn trust_tier(&self) -> TrustTier {
        TrustTier::Strict
    }

    fn verify_state_proof(&self, state_root: &str, proof: &str) -> Result<bool, StateProofError> {
        reject_unverified_state_proof("cosmos", state_root, proof)
    }

    fn get_state_root(&self) -> Result<String, StateProofError> {
        unavailable_state_root("cosmos")
    }
}

/// Adapter for Solana and SVM-compatible networks.
pub struct SolanaAdapter;

impl UniversalChainAdapter for SolanaAdapter {
    fn family(&self) -> ChainFamily {
        ChainFamily::SolanaSvm
    }

    fn chain(&self) -> Chain {
        Chain::Solana
    }

    fn validate_address(&self, address: &str) -> Result<(), String> {
        match decode_base58_len(address) {
            Some(32) => Ok(()),
            _ => Err("Invalid Solana address: must be a 32-byte Base58 public key".to_string()),
        }
    }

    fn estimate_fee(&self, _tx_params: &TxParams) -> Result<u64, String> {
        Ok(5000)
    }

    fn trust_tier(&self) -> TrustTier {
        TrustTier::Managed
    }

    fn verify_state_proof(&self, state_root: &str, proof: &str) -> Result<bool, StateProofError> {
        reject_unverified_state_proof("solana", state_root, proof)
    }

    fn get_state_root(&self) -> Result<String, StateProofError> {
        unavailable_state_root("solana")
    }
}

/// Adapter for Move-based networks (Aptos, Sui).
pub struct MoveAdapter {
    pub chain: Chain,
}

impl UniversalChainAdapter for MoveAdapter {
    fn family(&self) -> ChainFamily {
        ChainFamily::Move
    }

    fn chain(&self) -> Chain {
        self.chain.clone()
    }

    fn validate_address(&self, address: &str) -> Result<(), String> {
        let Some(hex) = address.strip_prefix("0x") else {
            return Err("Invalid Move address: expected 0x-prefixed hex".to_string());
        };
        if !hex.is_empty() && hex.len() <= 64 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
            Ok(())
        } else {
            Err("Invalid Move address: expected 0x followed by 1-64 hex characters".to_string())
        }
    }

    fn estimate_fee(&self, tx_params: &TxParams) -> Result<u64, String> {
        let base_fee = 1000u64;
        let storage_fee = tx_params
            .data
            .as_ref()
            .map(|d| d.len() as u64 * 2)
            .unwrap_or(0);
        Ok(base_fee + storage_fee)
    }

    fn trust_tier(&self) -> TrustTier {
        TrustTier::Managed
    }

    fn verify_state_proof(&self, state_root: &str, proof: &str) -> Result<bool, StateProofError> {
        reject_unverified_state_proof("move", state_root, proof)
    }

    fn get_state_root(&self) -> Result<String, StateProofError> {
        unavailable_state_root("move")
    }
}

/// Adapter for Statechain protocols (Spark, Mercury Layer).
pub struct StatechainAdapter {
    pub chain: Chain,
}

impl UniversalChainAdapter for StatechainAdapter {
    fn family(&self) -> ChainFamily {
        ChainFamily::Statechain
    }

    fn chain(&self) -> Chain {
        self.chain.clone()
    }

    fn validate_address(&self, address: &str) -> Result<(), String> {
        if address.len() >= 64
            && address.len() <= 66
            && address.chars().all(|c| c.is_ascii_hexdigit())
        {
            Ok(())
        } else {
            Err("Invalid statechain pubkey address".to_string())
        }
    }

    fn estimate_fee(&self, _tx_params: &TxParams) -> Result<u64, String> {
        Ok(500)
    }

    fn trust_tier(&self) -> TrustTier {
        TrustTier::Strict
    }

    fn verify_state_proof(&self, state_root: &str, proof: &str) -> Result<bool, StateProofError> {
        reject_unverified_state_proof("statechain", state_root, proof)
    }

    fn get_state_root(&self) -> Result<String, StateProofError> {
        unavailable_state_root("statechain")
    }
}

/// Adapter for Ark protocol implementations (Second, Arkade).
pub struct ArkAdapter {
    pub chain: Chain,
}

impl UniversalChainAdapter for ArkAdapter {
    fn family(&self) -> ChainFamily {
        ChainFamily::Ark
    }

    fn chain(&self) -> Chain {
        self.chain.clone()
    }

    fn validate_address(&self, address: &str) -> Result<(), String> {
        if address.starts_with("ark:") && address.len() >= 70 {
            Ok(())
        } else {
            Err("Invalid Ark vTXO address".to_string())
        }
    }

    fn estimate_fee(&self, _tx_params: &TxParams) -> Result<u64, String> {
        Ok(800)
    }

    fn trust_tier(&self) -> TrustTier {
        TrustTier::Strict
    }

    fn verify_state_proof(&self, state_root: &str, proof: &str) -> Result<bool, StateProofError> {
        reject_unverified_state_proof("ark", state_root, proof)
    }

    fn get_state_root(&self) -> Result<String, StateProofError> {
        unavailable_state_root("ark")
    }
}

/// Adapter for Bitcoin-secured PoS networks (Babylon, Core, Arch, Midl, Nomic, Side Protocol).
pub struct BPoSAdapter {
    pub chain: Chain,
}

impl UniversalChainAdapter for BPoSAdapter {
    fn family(&self) -> ChainFamily {
        ChainFamily::BPoS
    }

    fn chain(&self) -> Chain {
        self.chain.clone()
    }

    fn validate_address(&self, address: &str) -> Result<(), String> {
        if address.starts_with("bc1") || address.starts_with("bbn") {
            Ok(())
        } else {
            Err("Invalid BPoS address".to_string())
        }
    }

    fn estimate_fee(&self, _tx_params: &TxParams) -> Result<u64, String> {
        Ok(1200)
    }

    fn trust_tier(&self) -> TrustTier {
        TrustTier::Strict
    }

    fn verify_state_proof(&self, state_root: &str, proof: &str) -> Result<bool, StateProofError> {
        reject_unverified_state_proof("bpos", state_root, proof)
    }

    fn get_state_root(&self) -> Result<String, StateProofError> {
        unavailable_state_root("bpos")
    }
}

/// Adapter for federated Bitcoin sidechains (Liquid, Botanix, Bitlayer, Mezo).
pub struct FederationAdapter {
    pub chain: Chain,
}

impl UniversalChainAdapter for FederationAdapter {
    fn family(&self) -> ChainFamily {
        ChainFamily::Federation
    }

    fn chain(&self) -> Chain {
        self.chain.clone()
    }

    fn validate_address(&self, address: &str) -> Result<(), String> {
        let is_evm = address.starts_with("0x") && address.len() == 42;
        let is_btc = address.starts_with("bc1");
        if is_evm || is_btc {
            Ok(())
        } else {
            Err("Invalid federation address".to_string())
        }
    }

    fn estimate_fee(&self, _tx_params: &TxParams) -> Result<u64, String> {
        Ok(2000)
    }

    fn trust_tier(&self) -> TrustTier {
        TrustTier::Managed
    }

    fn verify_state_proof(&self, state_root: &str, proof: &str) -> Result<bool, StateProofError> {
        reject_unverified_state_proof("federation", state_root, proof)
    }

    fn get_state_root(&self) -> Result<String, StateProofError> {
        unavailable_state_root("federation")
    }
}

/// Adapter for merge-mined Bitcoin sidechains (Rootstock, Fractal).
pub struct MergeMinedAdapter {
    pub chain: Chain,
}

impl UniversalChainAdapter for MergeMinedAdapter {
    fn family(&self) -> ChainFamily {
        ChainFamily::MergeMined
    }

    fn chain(&self) -> Chain {
        self.chain.clone()
    }

    fn validate_address(&self, address: &str) -> Result<(), String> {
        let is_evm = address.starts_with("0x")
            && address.len() == 42
            && address[2..].chars().all(|c| c.is_ascii_hexdigit());
        let is_legacy = matches!(decode_base58_len(address), Some(25));
        if is_evm || is_legacy {
            Ok(())
        } else {
            Err("Invalid merge-mined address".to_string())
        }
    }

    fn estimate_fee(&self, _tx_params: &TxParams) -> Result<u64, String> {
        Ok(1500)
    }

    fn trust_tier(&self) -> TrustTier {
        TrustTier::Strict
    }

    fn verify_state_proof(&self, state_root: &str, proof: &str) -> Result<bool, StateProofError> {
        reject_unverified_state_proof("merge-mined", state_root, proof)
    }

    fn get_state_root(&self) -> Result<String, StateProofError> {
        unavailable_state_root("merge-mined")
    }
}

/// Adapter for Bitcoin rollups (Citrea, Alpen, Alkanes).
pub struct RollupAdapter {
    pub chain: Chain,
}

impl UniversalChainAdapter for RollupAdapter {
    fn family(&self) -> ChainFamily {
        ChainFamily::Rollup
    }

    fn chain(&self) -> Chain {
        self.chain.clone()
    }

    fn validate_address(&self, address: &str) -> Result<(), String> {
        if address.starts_with("0x") && address.len() == 42 {
            Ok(())
        } else {
            Err("Invalid rollup address".to_string())
        }
    }

    fn estimate_fee(&self, tx_params: &TxParams) -> Result<u64, String> {
        let base_fee = 1500u64;
        let data_fee = tx_params
            .data
            .as_ref()
            .map(|d| d.len() as u64 * 8)
            .unwrap_or(0);
        Ok(base_fee + data_fee)
    }

    fn trust_tier(&self) -> TrustTier {
        TrustTier::Expedient
    }

    fn verify_state_proof(&self, state_root: &str, proof: &str) -> Result<bool, StateProofError> {
        reject_unverified_state_proof("rollup", state_root, proof)
    }

    fn get_state_root(&self) -> Result<String, StateProofError> {
        unavailable_state_root("rollup")
    }
}

/// Adapter for alternative EVM rollups (BOB, Merlin, Bsquared, Hemi, Corn, Rollux).
pub struct AltRollupAdapter {
    pub chain: Chain,
}

impl UniversalChainAdapter for AltRollupAdapter {
    fn family(&self) -> ChainFamily {
        ChainFamily::AltRollup
    }

    fn chain(&self) -> Chain {
        self.chain.clone()
    }

    fn validate_address(&self, address: &str) -> Result<(), String> {
        if address.starts_with("0x") && address.len() == 42 {
            Ok(())
        } else {
            Err("Invalid alt-rollup address".to_string())
        }
    }

    fn estimate_fee(&self, tx_params: &TxParams) -> Result<u64, String> {
        let base_fee = 2000u64;
        let data_fee = tx_params
            .data
            .as_ref()
            .map(|d| d.len() as u64 * 10)
            .unwrap_or(0);
        Ok(base_fee + data_fee)
    }

    fn trust_tier(&self) -> TrustTier {
        TrustTier::Expedient
    }

    fn verify_state_proof(&self, state_root: &str, proof: &str) -> Result<bool, StateProofError> {
        reject_unverified_state_proof("alt-rollup", state_root, proof)
    }

    fn get_state_root(&self) -> Result<String, StateProofError> {
        unavailable_state_root("alt-rollup")
    }
}

/// Adapter for Starknet, a Cairo-VM validity rollup.
///
/// Starknet addresses are felt252 values rendered as `0x` plus up to 64 hex
/// digits, not EVM 20-byte addresses. Core has no audited STARK verifier
/// wired in, so state proofs fail closed.
pub struct StarknetAdapter;

impl UniversalChainAdapter for StarknetAdapter {
    fn family(&self) -> ChainFamily {
        ChainFamily::ZkRollup
    }

    fn chain(&self) -> Chain {
        Chain::Starknet
    }

    fn validate_address(&self, address: &str) -> Result<(), String> {
        let Some(hex) = address.strip_prefix("0x") else {
            return Err("Invalid Starknet address: expected 0x-prefixed felt".to_string());
        };
        if !hex.is_empty() && hex.len() <= 64 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
            Ok(())
        } else {
            Err("Invalid Starknet address: expected 0x followed by 1-64 hex characters".to_string())
        }
    }

    fn estimate_fee(&self, tx_params: &TxParams) -> Result<u64, String> {
        let base_fee = 2000u64;
        let data_fee = tx_params
            .data
            .as_ref()
            .map(|d| d.len() as u64 * 10)
            .unwrap_or(0);
        Ok(base_fee + data_fee)
    }

    fn trust_tier(&self) -> TrustTier {
        TrustTier::Managed
    }

    fn verify_state_proof(&self, state_root: &str, proof: &str) -> Result<bool, StateProofError> {
        reject_unverified_state_proof("starknet", state_root, proof)
    }

    fn get_state_root(&self) -> Result<String, StateProofError> {
        unavailable_state_root("starknet")
    }
}

/// Adapter for alternative Layer-1 chains with Bitcoin bridging (BEVM, GOAT).
pub struct AltLayer1Adapter {
    pub chain: Chain,
}

impl UniversalChainAdapter for AltLayer1Adapter {
    fn family(&self) -> ChainFamily {
        ChainFamily::AltLayer1
    }

    fn chain(&self) -> Chain {
        self.chain.clone()
    }

    fn validate_address(&self, address: &str) -> Result<(), String> {
        if address.starts_with("0x") && address.len() == 42 {
            Ok(())
        } else {
            Err("Invalid alt-L1 address".to_string())
        }
    }

    fn estimate_fee(&self, _tx_params: &TxParams) -> Result<u64, String> {
        Ok(3000)
    }

    fn trust_tier(&self) -> TrustTier {
        TrustTier::Expedient
    }

    fn verify_state_proof(&self, state_root: &str, proof: &str) -> Result<bool, StateProofError> {
        reject_unverified_state_proof("alt-layer1", state_root, proof)
    }

    fn get_state_root(&self) -> Result<String, StateProofError> {
        unavailable_state_root("alt-layer1")
    }
}

/// Adapter for hybrid/other architectures (Internet Computer, Flashnet).
pub struct HybridAdapter {
    pub chain: Chain,
}

impl UniversalChainAdapter for HybridAdapter {
    fn family(&self) -> ChainFamily {
        ChainFamily::Hybrid
    }

    fn chain(&self) -> Chain {
        self.chain.clone()
    }

    fn validate_address(&self, address: &str) -> Result<(), String> {
        if address.len() >= 20 {
            Ok(())
        } else {
            Err("Invalid hybrid address".to_string())
        }
    }

    fn estimate_fee(&self, _tx_params: &TxParams) -> Result<u64, String> {
        Ok(5000)
    }

    fn trust_tier(&self) -> TrustTier {
        TrustTier::Expedient
    }

    fn verify_state_proof(&self, state_root: &str, proof: &str) -> Result<bool, StateProofError> {
        reject_unverified_state_proof("hybrid", state_root, proof)
    }

    fn get_state_root(&self) -> Result<String, StateProofError> {
        unavailable_state_root("hybrid")
    }
}

/// Adapter for Substrate-based networks (Polkadot, Kusama).
pub struct SubstrateAdapter {
    pub chain: Chain,
}

impl UniversalChainAdapter for SubstrateAdapter {
    fn family(&self) -> ChainFamily {
        ChainFamily::Substrate
    }

    fn chain(&self) -> Chain {
        self.chain.clone()
    }

    fn validate_address(&self, address: &str) -> Result<(), String> {
        match decode_base58_len(address) {
            Some(35) | Some(36) => Ok(()),
            _ => Err("Invalid Substrate address: expected SS58 format".to_string()),
        }
    }

    fn estimate_fee(&self, _tx_params: &TxParams) -> Result<u64, String> {
        Ok(100)
    }

    fn trust_tier(&self) -> TrustTier {
        TrustTier::Strict
    }

    fn verify_state_proof(&self, state_root: &str, proof: &str) -> Result<bool, StateProofError> {
        reject_unverified_state_proof("substrate", state_root, proof)
    }

    fn get_state_root(&self) -> Result<String, StateProofError> {
        unavailable_state_root("substrate")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bitcoin_adapter_fee() {
        let adapter = BitcoinAdapter;
        let tx = TxParams {
            amount_sats: 100_000,
            destination: "bc1q".to_string(),
            data: Some(vec![0u8; 100]),
        };
        assert_eq!(adapter.estimate_fee(&tx).unwrap(), 2000);
    }

    #[test]
    fn test_evm_adapter_fee() {
        let adapter = EvmAdapter {
            chain: Chain::Ethereum,
        };
        let tx = TxParams {
            amount_sats: 100_000,
            destination: "0x".to_string(),
            data: Some(vec![0u8; 10]),
        };
        assert_eq!(adapter.estimate_fee(&tx).unwrap(), 21160);
    }

    #[test]
    fn test_cosmos_adapter_validation() {
        let adapter = CosmosAdapter {
            chain: Chain::CosmosHub,
        };
        assert!(adapter
            .validate_address("cosmos1abcdefghijklmnopqrstuvwxyz012345")
            .is_ok());
        assert!(adapter.validate_address("too_short").is_err());
        assert!(adapter.validate_address("cosmos1UPPERCASE").is_err());
    }

    #[test]
    fn test_cosmos_adapter_accepts_non_cosmos_hrps() {
        let adapter = CosmosAdapter {
            chain: Chain::Celestia,
        };
        assert!(adapter
            .validate_address("celestia1abcdefghijklmnopqrstuvwxyz012345")
            .is_ok());
        assert!(adapter
            .validate_address("osmo1abcdefghijklmnopqrstuvwxyz012345")
            .is_ok());
    }

    #[test]
    fn test_solana_adapter_validation() {
        let adapter = SolanaAdapter;
        assert!(adapter
            .validate_address("H6AR6iE_not_really_base58_but_right_length")
            .is_err());
        assert!(adapter
            .validate_address("So11111111111111111111111111111111111111112")
            .is_ok());
        assert!(adapter
            .validate_address("11111111111111111111111111111111")
            .is_ok());
        assert!(adapter.validate_address("1111").is_err());
    }

    #[test]
    fn test_move_adapter_validation() {
        let adapter = MoveAdapter {
            chain: Chain::Aptos,
        };
        let long_addr = format!("0x{}", "a".repeat(64));
        assert!(adapter.validate_address(&long_addr).is_ok());
        assert!(adapter.validate_address("0x1").is_ok());
        assert!(adapter
            .validate_address(&format!("0x{}", "a".repeat(65)))
            .is_err());
        assert!(adapter.validate_address("0xzz").is_err());
    }

    #[test]
    fn test_bitcoin_adapter_rejects_malformed() {
        let adapter = BitcoinAdapter;
        assert!(adapter
            .validate_address("bc1qxy2kgdygjrsqtzq2n0yrf2493p83kkfjhx0wlh")
            .is_ok());
        assert!(adapter
            .validate_address("1BoatSLRHtKNngkdXEeobR76b53LETtpyT")
            .is_ok());
        assert!(adapter.validate_address("bc1q").is_err());
        assert!(adapter.validate_address("1").is_err());
        assert!(adapter.validate_address("bc1q_babylon").is_err());
    }

    #[test]
    fn test_starknet_adapter_validation() {
        let adapter = StarknetAdapter;
        assert_eq!(adapter.family(), ChainFamily::ZkRollup);
        assert_eq!(adapter.chain(), Chain::Starknet);
        assert_eq!(adapter.trust_tier(), TrustTier::Managed);
        assert!(adapter
            .validate_address("0x049d36570d4e46f48e99674bd3fcc84644ddd6b96f7c741b1562b82f9e004dc7")
            .is_ok());
        assert!(adapter.validate_address("0x1").is_ok());
        // A 40-hex EVM address is syntactically a valid felt; the regression
        // being guarded is the old 42-character cap, not felt length.
        assert!(adapter
            .validate_address("0x1111111111111111111111111111111111111111")
            .is_ok());
        assert!(adapter.validate_address("0x").is_err());
        assert!(adapter.validate_address("049d36").is_err());
        assert!(adapter
            .validate_address(&format!("0x{}", "a".repeat(65)))
            .is_err());
        assert!(adapter.validate_address("0xzz").is_err());
    }

    #[test]
    fn test_all_state_proof_adapters_fail_closed() {
        let bitcoin = BitcoinAdapter;
        let evm = EvmAdapter {
            chain: Chain::Ethereum,
        };
        let cosmos = CosmosAdapter {
            chain: Chain::CosmosHub,
        };
        let solana = SolanaAdapter;
        let move_adapter = MoveAdapter {
            chain: Chain::Aptos,
        };
        let substrate = SubstrateAdapter {
            chain: Chain::Polkadot,
        };
        let statechain = StatechainAdapter {
            chain: Chain::Spark,
        };
        let ark = ArkAdapter {
            chain: Chain::Second,
        };
        let bpos = BPoSAdapter {
            chain: Chain::Babylon,
        };
        let federation = FederationAdapter {
            chain: Chain::Liquid,
        };
        let merge_mined = MergeMinedAdapter {
            chain: Chain::Rootstock,
        };
        let rollup = RollupAdapter {
            chain: Chain::Citrea,
        };
        let alt_rollup = AltRollupAdapter { chain: Chain::Bob };
        let alt_l1 = AltLayer1Adapter { chain: Chain::Bevm };
        let hybrid = HybridAdapter {
            chain: Chain::InternetComputer,
        };
        let starknet = StarknetAdapter;

        let adapters: [&dyn UniversalChainAdapter; 16] = [
            &bitcoin,
            &evm,
            &cosmos,
            &solana,
            &move_adapter,
            &substrate,
            &statechain,
            &ark,
            &bpos,
            &federation,
            &merge_mined,
            &rollup,
            &alt_rollup,
            &alt_l1,
            &hybrid,
            &starknet,
        ];

        for adapter in adapters {
            assert!(matches!(
                adapter.verify_state_proof("root", "non-empty garbage"),
                Err(StateProofError::Unsupported { .. })
            ));
            assert!(matches!(
                adapter.verify_state_proof("wrong-root", "non-empty garbage"),
                Err(StateProofError::Unsupported { .. })
            ));
            assert!(matches!(
                adapter.verify_state_proof("", "proof"),
                Err(StateProofError::MalformedInput(_))
            ));
            assert!(matches!(
                adapter.get_state_root(),
                Err(StateProofError::Unavailable { .. })
            ));
        }
    }
}
