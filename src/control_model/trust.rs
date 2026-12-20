use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Chain {
    // ── Bitcoin L1 ──
    Bitcoin,
    // ── Bitcoin Native (bitcoinlayers.org) ──
    Lightning,
    Spark,
    Second,
    MercuryLayer,
    Arkade,
    // ── Sidesystems (bitcoinlayers.org) ──
    Stacks,
    Liquid,
    Rootstock,
    Botanix,
    Citrea,
    Alpen,
    Arch,
    Midl,
    Nomic,
    SideProtocol,
    // ── Other Bitcoin-adjacent (bitcoinlayers.org) ──
    Babylon,
    Bob,
    Mezo,
    Alkanes,
    Bevm,
    Bitlayer,
    Bsquared,
    Core,
    Corn,
    Flashnet,
    Fractal,
    Goat,
    Hemi,
    InternetComputer,
    Merlin,
    Rgb,
    Rollux,
    Starknet,
    // ── Cross-ecosystem ──
    Ethereum,
    Base,
    Arbitrum,
    Optimism,
    Polygon,
    CosmosHub,
    Osmosis,
    Celestia,
    Solana,
    Eclipse,
    Aptos,
    Sui,
    Polkadot,
    Kusama,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ChainFamily {
    /// Bitcoin L1 and UTXO-native protocols (Lightning, statechains, Ark).
    BitcoinUtxo,
    /// Statechain protocols (Spark, Mercury Layer).
    Statechain,
    /// Ark protocol and its implementations.
    Ark,
    /// Bitcoin-secured Proof-of-Stake networks.
    BPoS,
    /// Federated Bitcoin sidechains (Liquid, Botanix, Bitlayer, Mezo).
    Federation,
    /// Merge-mined Bitcoin sidechains (Rootstock, Fractal).
    MergeMined,
    /// Bitcoin anchor/anchor-based layers (Stacks).
    Anchor,
    /// Bitcoin rollups (Citrea, Alpen, Alkanes).
    Rollup,
    /// Alternative EVM rollup designs (BOB, Merlin, Bsquared, Hemi, Corn, Rollux).
    AltRollup,
    /// Validity rollups with a non-EVM VM and a STARK proof model (Starknet/Cairo).
    ZkRollup,
    /// Alternative Layer-1 chains with Bitcoin bridging (BEVM, GOAT).
    AltLayer1,
    /// Client-side validation protocols (RGB).
    Csv,
    /// EVM-compatible chains.
    Evm,
    /// Cosmos/IBC ecosystem.
    CosmosIbc,
    /// Solana SVM ecosystem.
    SolanaSvm,
    /// Move-based chains (Aptos, Sui).
    Move,
    /// Substrate/Polkadot ecosystem.
    Substrate,
    /// Other/hybrid architectures (Internet Computer, Flashnet).
    Hybrid,
}

impl Chain {
    /// Returns the canonical coarse family for this chain.
    ///
    /// Bitcoin-anchored lanes such as Stacks, Liquid, Lightning, and Babylon
    /// intentionally reuse `BitcoinUtxo` in this shared taxonomy. Concrete
    /// adapters still advertise their chain-specific operations, address
    /// formats, and proof capabilities separately.
    pub fn family(&self) -> ChainFamily {
        match self {
            // ── Bitcoin L1 ──
            Self::Bitcoin => ChainFamily::BitcoinUtxo,
            // ── Bitcoin Native (bitcoinlayers.org) ──
            Self::Lightning => ChainFamily::BitcoinUtxo,
            Self::Spark | Self::MercuryLayer => ChainFamily::Statechain,
            Self::Second | Self::Arkade => ChainFamily::Ark,
            // ── Sidesystems ──
            Self::Stacks => ChainFamily::Anchor,
            Self::Liquid => ChainFamily::Federation,
            Self::Rootstock => ChainFamily::MergeMined,
            Self::Botanix => ChainFamily::Federation,
            Self::Citrea | Self::Alpen => ChainFamily::Rollup,
            Self::Arch | Self::Midl | Self::Nomic | Self::SideProtocol => ChainFamily::BPoS,
            // ── Other Bitcoin-adjacent ──
            Self::Babylon | Self::Core => ChainFamily::BPoS,
            Self::Bob | Self::Bsquared | Self::Hemi | Self::Corn | Self::Merlin | Self::Rollux => {
                ChainFamily::AltRollup
            }
            Self::Mezo | Self::Bitlayer => ChainFamily::Federation,
            Self::Alkanes => ChainFamily::Rollup,
            Self::Bevm | Self::Goat => ChainFamily::AltLayer1,
            Self::Fractal => ChainFamily::MergeMined,
            Self::Flashnet => ChainFamily::Hybrid,
            Self::InternetComputer => ChainFamily::Hybrid,
            Self::Rgb => ChainFamily::Csv,
            Self::Starknet => ChainFamily::ZkRollup,
            // ── Cross-ecosystem ──
            Self::Ethereum | Self::Base | Self::Arbitrum | Self::Optimism | Self::Polygon => {
                ChainFamily::Evm
            }
            Self::CosmosHub | Self::Osmosis | Self::Celestia => ChainFamily::CosmosIbc,
            Self::Solana | Self::Eclipse => ChainFamily::SolanaSvm,
            Self::Aptos | Self::Sui => ChainFamily::Move,
            Self::Polkadot | Self::Kusama => ChainFamily::Substrate,
        }
    }
}

/// Returns the canonical coarse [`Chain`] to [`ChainFamily`] mapping shared by
/// signing, verification, and downstream protocol contracts.
pub fn chain_family_for(chain: &Chain) -> ChainFamily {
    chain.family()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum TrustTier {
    Strict,
    Managed,
    Expedient,
    ObserverOnly,
}

impl TrustTier {
    pub fn is_production_allowed(&self) -> bool {
        matches!(
            self,
            TrustTier::Strict | TrustTier::Managed | TrustTier::Expedient
        )
    }

    pub fn requires_light_client(&self) -> bool {
        matches!(self, TrustTier::Strict)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VerificationClass {
    LightClient,
    ExternalQuorum,
    AppDefinedMultiVerifier,
    SharedPos,
    NativeObservation,
    ZkVerified,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FinalityClass {
    Economic,
    Probabilistic,
    Deterministic,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VerificationStatus {
    Verified,
    Degraded,
    Blocked,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BridgeSystem {
    // ── Canonical Bitcoin bridges ──
    /// Bitcoin L1 finality (native).
    BitcoinFinality,
    /// Lightning Network.
    Lightning,
    /// BitVM2 SNARK verification bridge.
    Bitvm2,
    /// Stacks Nakamoto sBTC peg.
    StacksNakamoto,
    /// Babylon Bitcoin staking protocol.
    BabylonStaking,
    /// Citrea zero-knowledge rollup bridge.
    CitreaZk,
    /// Alpen rollup bridge.
    AlpenBridge,
    /// Rootstock Powpeg.
    RootstockPowpeg,
    /// Liquid federated peg.
    LiquidPeg,
    /// Botanix Spiderchain federation.
    BotanixSpiderchain,
    /// RGB client-side validation bridge.
    RgbCsv,
    /// Merlin Chain bridge.
    MerlinBridge,
    /// BOB (Build on Bitcoin) bridge.
    BobBridge,
    /// Bsquared Network bridge.
    BsquaredBridge,
    /// Core bridge.
    CoreBridge,
    /// BEVM bridge.
    BevmBridge,
    /// Fractal merge-mined bridge.
    FractalBridge,
    /// Bitlayer federation bridge.
    BitlayerBridge,
    /// Ark protocol bridge.
    ArkBridge,
    /// Spark statechain bridge.
    SparkBridge,
    // ── Cross-ecosystem bridges ──
    Ibc,
    WormholeNtt,
    Hyperlane,
    LayerZeroV2,
    Axelar,
    ChainlinkCcip,
    NearChainSignatures,
    CircleCctp,
    NexusZkVM,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProofEnvelope {
    pub system: BridgeSystem,
    pub system_version: String,
    pub trust_tier: TrustTier,
    pub verification_class: VerificationClass,
    pub source_chain_id: String,
    pub destination_chain_id: String,
    pub finality_class: FinalityClass,
    pub min_confirmations: u32,
    pub observed_at: chrono::DateTime<chrono::Utc>,
    pub expires_at: chrono::DateTime<chrono::Utc>,
    pub proof_ref: String,
    pub evidence_hash: String,
    pub evidence_uri: Option<String>,
    pub verifier_set_ref: String,
    pub security_params: serde_json::Value,
    pub verification_status: VerificationStatus,
    pub verification_reason: Option<String>,
}

pub fn validate_trust_tier_policy(
    tier: TrustTier,
    verification: VerificationClass,
) -> Result<(), String> {
    if !tier.is_production_allowed() {
        return Err(format!(
            "Trust tier {:?} is not allowed in production",
            tier
        ));
    }

    if tier.requires_light_client() && verification != VerificationClass::LightClient {
        return Err(format!(
            "Strict trust tier requires light_client verification, but found {:?}",
            verification
        ));
    }

    Ok(())
}

/// Legacy, unversioned risk-assessment wire/source shape retained for compatibility.
///
/// New canonical metadata must use the additive schema-v1 API in [`super::risk`]. This type is
/// intentionally neither deprecated nor extended so existing downstream JSON and Rust sources
/// continue to compile and deserialize unchanged.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct RiskAssessment {
    pub overall_level: String,
    pub da_score: u32,
    pub settlement_score: u32,
    pub bridge_score: u32,
    pub exit_mechanism_score: u32,
    pub operators_score: u32,
    pub decentralization_score: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct RailTrustAssumptions {
    pub security_anchor: String,
    pub operator_dependency: String,
    pub liveness_assumption: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct RailFinalitySemantics {
    pub confirmation_model: String,
    pub settlement_layer: String,
    pub typical_finality_window: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct RailCustodyModel {
    pub asset_control_model: String,
    pub signer_architecture: String,
    pub redemption_path: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct RailComplianceConstraints {
    pub baseline_controls: Vec<String>,
    pub jurisdictional_scope: String,
    pub monitoring_requirements: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct RailOperationalCapabilities {
    pub supported_flows: Vec<String>,
    pub integration_modes: Vec<String>,
    pub resilience_features: Vec<String>,
}

/// Legacy, unversioned rail metadata shape retained for compatibility.
///
/// Canonical profiles may carry this shape only through the versioned
/// [`super::risk::VersionedRailMetadata`] wrapper, which validates its schema version and target
/// family. The fields below remain unchanged for existing consumers.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct RailMetadata {
    pub rail_family: ChainFamily,
    pub trust_assumptions: RailTrustAssumptions,
    pub finality_semantics: RailFinalitySemantics,
    pub custody_model: RailCustodyModel,
    pub compliance_constraints: RailComplianceConstraints,
    pub operational_capabilities: RailOperationalCapabilities,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum SessionLifecycleStatus {
    PendingAttestation,
    Active,
    Suspended,
    Revoked,
    Expired,
}

