//! Offline capability declarations. Validation is structural, not producer authentication.
//! Registry membership, runtime health, and production qualification are separate facts.

use crate::control_model::{chain_family_for, Chain, ChainFamily, ALL_CHAINS, ALL_CHAIN_FAMILIES};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::sync::OnceLock;

pub const CAPABILITY_SCHEMA_VERSION: u32 = 1;
pub const CHAIN_TAXONOMY_VERSION: &str = "1.0.0";
pub const MAX_MANIFEST_LIFETIME_SECONDS: u64 = 86_400;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct KnownChain {
    pub chain: Chain,
    pub family: ChainFamily,
}

/// Canonical known identifiers; this list makes no runtime support claim.
pub fn known_chains() -> Vec<KnownChain> {
    ALL_CHAINS
        .iter()
        .map(|chain| KnownChain {
            chain: chain.clone(),
            family: chain_family_for(chain),
        })
        .collect()
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CapabilityOperation {
    Observe,
    Verify,
    Route,
    Prepare,
    Sign,
    Broadcast,
    Recover,
    DelegatedExecute,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceState {
    NotEvidenced,
    Partial,
    Evidenced,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ProductionSupport {
    Unsupported,
    Conditional,
    ProductionSupported,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RuntimeState {
    Unavailable,
    Configured,
    Healthy,
    Degraded,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct CapabilityEvidence {
    pub api: EvidenceState,
    pub implementation: EvidenceState,
    pub integration: EvidenceState,
    pub independent_review: EvidenceState,
    pub production_support: ProductionSupport,
    pub references: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct OperationCapability {
    pub chain: Chain,
    pub network: String,
    pub operation: CapabilityOperation,
    pub runtime_state: RuntimeState,
    pub evidence: CapabilityEvidence,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct CapabilityManifest {
    pub schema_version: u32,
    pub taxonomy_version: String,
    pub repository: String,
    pub revision: String,
    pub trust_root: Chain,
    pub universal_chain: bool,
    pub native_conxian_token: bool,
    /// Unix seconds. The consumer supplies its own clock to validate_at.
    pub observed_at: u64,
    pub expires_at: u64,
    pub operations: Vec<OperationCapability>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapabilityManifestError {
    IncompatibleVersion,
    ArchitectureMismatch,
    InvalidProvenance,
    InvalidLifetime,
    TooManyOperations,
    InvalidNetwork,
    DuplicateOperation,
    InvalidEvidenceReference,
    UnqualifiedProductionClaim,
    StaleArtifact,
}

impl std::fmt::Display for CapabilityManifestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "invalid capability manifest: {self:?}")
    }
}

impl std::error::Error for CapabilityManifestError {}

impl CapabilityManifest {
    /// Reject incompatible, stale, lossy, duplicate, and unsupported declarations.
    /// This does not authenticate the producer or verify referenced evidence.
    /// Consumers must bind the authenticated provider and deployment independently.
    pub fn validate_at(&self, now: u64) -> Result<(), CapabilityManifestError> {
        use CapabilityManifestError as E;
        if self.schema_version != CAPABILITY_SCHEMA_VERSION
            || self.taxonomy_version != CHAIN_TAXONOMY_VERSION
        {
            return Err(E::IncompatibleVersion);
        }
        if self.trust_root != Chain::Bitcoin || !self.universal_chain || self.native_conxian_token {
            return Err(E::ArchitectureMismatch);
        }
        let repository_parts: Vec<_> = self.repository.split('/').collect();
        if repository_parts.len() != 2
            || repository_parts.iter().any(|part| {
                part.is_empty()
                    || part.len() > 100
                    || !part
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
            })
            || self.revision.len() != 40
            || !self.revision.bytes().all(|b| b.is_ascii_hexdigit())
            || self.revision.bytes().all(|b| b == b'0')
        {
            return Err(E::InvalidProvenance);
        }
        if self.observed_at == 0
            || self.observed_at > now
            || self.expires_at <= now
            || self.expires_at <= self.observed_at
            || self.expires_at - self.observed_at > MAX_MANIFEST_LIFETIME_SECONDS
        {
            return Err(E::InvalidLifetime);
        }
        if self.operations.len() > 4096 {
            return Err(E::TooManyOperations);
        }
        let mut seen = BTreeSet::new();
        for row in &self.operations {
            if row.network.is_empty()
                || row.network.len() > 64
                || !row
                    .network
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"-_".contains(&b))
            {
                return Err(E::InvalidNetwork);
            }
            // Serialization preserves exact chain identifiers, not coarse family aliases.
            let key = serde_json::to_string(&(&row.chain, &row.network, row.operation))
                .map_err(|_| E::InvalidProvenance)?;
            if !seen.insert(key) {
                return Err(E::DuplicateOperation);
            }
            let evidence = &row.evidence;
            if evidence.references.len() > 32
                || evidence
                    .references
                    .iter()
                    .any(|r| r.trim().is_empty() || r.len() > 2048)
            {
                return Err(E::InvalidEvidenceReference);
            }
            if evidence.production_support == ProductionSupport::ProductionSupported
                && (row.runtime_state != RuntimeState::Healthy
                    || [
                        evidence.api,
                        evidence.implementation,
                        evidence.integration,
                        evidence.independent_review,
                    ]
                    .iter()
                    .any(|s| *s != EvidenceState::Evidenced)
                    || evidence.references.is_empty())
            {
                return Err(E::UnqualifiedProductionClaim);
            }
        }
        Ok(())
    }
}

// ── Published known-identifier contract ──────────────────────────────────────
//
// The artifact at `data/capability/v1.json` is generated from `ALL_CHAINS`,
// `ALL_CHAIN_FAMILIES` and `chain_family_for`, then embedded here so that a stale
// checked-in copy is a runtime error rather than only a test failure.

/// Stable identifier of the published contract document.
pub const CAPABILITY_CONTRACT_ID: &str = "conxian.capability.known-identifiers";
/// Version of the published contract document, independent of the wire schema.
pub const CAPABILITY_CONTRACT_VERSION: &str = "1.0.0";
/// Oldest consumer declaration schema this crate accepts.
pub const MIN_CONSUMER_SCHEMA_VERSION: u32 = 1;
/// Newest consumer declaration schema this crate accepts.
pub const MAX_CONSUMER_SCHEMA_VERSION: u32 = 1;

/// Declared maturity of one chain identifier. The states are cumulative only in the
/// sense that each must be evidenced separately; no state implies the next.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum MaturityState {
    Known,
    Implemented,
    Integrated,
    Reviewed,
    ProductionSupported,
}

/// Canonical order of the maturity axes.
pub const ALL_MATURITY_STATES: &[MaturityState] = &[
    MaturityState::Known,
    MaturityState::Implemented,
    MaturityState::Integrated,
    MaturityState::Reviewed,
    MaturityState::ProductionSupported,
];

impl MaturityState {
    /// Anything beyond `known` must cite evidence.
    pub fn requires_evidence(self) -> bool {
        self != Self::Known
    }
}

/// Machine-readable statement of exact known identifiers, family assignment and
/// architecture. It carries no runtime, provider or production claim.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct KnownIdentifierContract {
    pub contract_id: String,
    pub contract_version: String,
    pub schema_version: u32,
    pub taxonomy_version: String,
    pub min_consumer_schema_version: u32,
    pub max_consumer_schema_version: u32,
    pub trust_root: Chain,
    pub universal_chain: bool,
    pub native_conxian_token: bool,
    pub maturity_states: Vec<MaturityState>,
    pub families: Vec<ChainFamily>,
    pub chains: Vec<KnownChain>,
}

/// Build the contract from the canonical taxonomy.
pub fn known_identifier_contract() -> KnownIdentifierContract {
    KnownIdentifierContract {
        contract_id: CAPABILITY_CONTRACT_ID.into(),
        contract_version: CAPABILITY_CONTRACT_VERSION.into(),
        schema_version: CAPABILITY_SCHEMA_VERSION,
        taxonomy_version: CHAIN_TAXONOMY_VERSION.into(),
        min_consumer_schema_version: MIN_CONSUMER_SCHEMA_VERSION,
        max_consumer_schema_version: MAX_CONSUMER_SCHEMA_VERSION,
        trust_root: Chain::Bitcoin,
        universal_chain: true,
        native_conxian_token: false,
        maturity_states: ALL_MATURITY_STATES.to_vec(),
        families: ALL_CHAIN_FAMILIES.to_vec(),
        chains: known_chains(),
    }
}

/// Serialize the contract exactly as published: pretty JSON plus a trailing newline.
pub fn known_identifier_contract_json() -> String {
    let mut json = serde_json::to_string_pretty(&known_identifier_contract())
        .expect("canonical capability contract is serializable");
    json.push('\n');
    json
}

impl KnownIdentifierContract {
    /// Reject a document that is not this crate's own current taxonomy.
    pub fn validate(&self) -> Result<(), CapabilityManifestError> {
        use CapabilityManifestError as E;
        if self.contract_id != CAPABILITY_CONTRACT_ID
            || self.contract_version != CAPABILITY_CONTRACT_VERSION
            || self.schema_version != CAPABILITY_SCHEMA_VERSION
            || self.taxonomy_version != CHAIN_TAXONOMY_VERSION
            || self.min_consumer_schema_version > self.max_consumer_schema_version
        {
            return Err(E::IncompatibleVersion);
        }
        if self.trust_root != Chain::Bitcoin || !self.universal_chain || self.native_conxian_token {
            return Err(E::ArchitectureMismatch);
        }
        if self.maturity_states != ALL_MATURITY_STATES
            || self.families != ALL_CHAIN_FAMILIES
            || self.chains != known_chains()
        {
            return Err(E::StaleArtifact);
        }
        Ok(())
    }
}

const CAPABILITY_CONTRACT_JSON: &str = include_str!("../data/capability/v1.json");

static CAPABILITY_CONTRACT: OnceLock<Result<KnownIdentifierContract, CapabilityManifestError>> =
    OnceLock::new();

/// Checked-in contract source, byte-for-byte.
pub fn capability_contract_json() -> &'static str {
    CAPABILITY_CONTRACT_JSON
}

/// Parse and validate the checked-in contract once, then return the cached result.
pub fn capability_contract() -> Result<&'static KnownIdentifierContract, CapabilityManifestError> {
    match CAPABILITY_CONTRACT.get_or_init(|| {
        let contract: KnownIdentifierContract = serde_json::from_str(CAPABILITY_CONTRACT_JSON)
            .map_err(|_| CapabilityManifestError::StaleArtifact)?;
        contract.validate()?;
        Ok(contract)
    }) {
        Ok(contract) => Ok(contract),
        Err(error) => Err(*error),
    }
}

// ── Consumer declarations ────────────────────────────────────────────────────

/// One chain a consumer declares, with the maturity it can actually evidence.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ConsumerChainDeclaration {
    pub chain: Chain,
    pub family: ChainFamily,
    pub maturity: MaturityState,
    #[serde(default)]
    pub evidence: Vec<String>,
}

/// A downstream repository's declaration against this contract.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ConsumerCapabilityDeclaration {
    pub consumer: String,
    pub schema_version: u32,
    pub taxonomy_version: String,
    pub trust_root: Chain,
    pub universal_chain: bool,
    pub native_conxian_token: bool,
    pub chains: Vec<ConsumerChainDeclaration>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConsumerDeclarationError {
    IncompatibleSchemaVersion,
    StaleTaxonomyVersion,
    ArchitectureMismatch,
    InvalidConsumer,
    UnknownChain(Chain),
    MissingChain(Chain),
    DuplicateChain(Chain),
    LossyFamily {
        chain: Chain,
        declared: ChainFamily,
        canonical: ChainFamily,
    },
    OverstatedMaturity {
        chain: Chain,
        maturity: MaturityState,
    },
    InvalidEvidenceReference,
}

impl std::fmt::Display for ConsumerDeclarationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "invalid consumer capability declaration: {self:?}")
    }
}

impl std::error::Error for ConsumerDeclarationError {}

impl ConsumerCapabilityDeclaration {
    /// Validate identity, version, family assignment and evidence requirements.
    /// Omitted chains are allowed: omission never asserts support.
    pub fn validate(&self) -> Result<(), ConsumerDeclarationError> {
        self.validate_scope(false)
    }

    /// As [`Self::validate`], and additionally require every canonical chain to be
    /// declared. Use this when the consumer claims full taxonomy coverage.
    pub fn validate_complete(&self) -> Result<(), ConsumerDeclarationError> {
        self.validate_scope(true)
    }

    fn validate_scope(&self, require_complete: bool) -> Result<(), ConsumerDeclarationError> {
        use ConsumerDeclarationError as E;
        if self.schema_version < MIN_CONSUMER_SCHEMA_VERSION
            || self.schema_version > MAX_CONSUMER_SCHEMA_VERSION
        {
            return Err(E::IncompatibleSchemaVersion);
        }
        if self.taxonomy_version != CHAIN_TAXONOMY_VERSION {
            return Err(E::StaleTaxonomyVersion);
        }
        if self.trust_root != Chain::Bitcoin || !self.universal_chain || self.native_conxian_token {
            return Err(E::ArchitectureMismatch);
        }
        let mut parts = self.consumer.split('/');
        let (owner, name) = match (parts.next(), parts.next(), parts.next()) {
            (Some(owner), Some(name), None) => (owner, name),
            _ => return Err(E::InvalidConsumer),
        };
        if [owner, name].iter().any(|part| {
            part.is_empty()
                || part.len() > 100
                || !part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        }) {
            return Err(E::InvalidConsumer);
        }
        let mut seen = BTreeSet::new();
        for row in &self.chains {
            // Exact chain identity: a family alias is not a chain identifier.
            let key = serde_json::to_string(&row.chain).map_err(|_| E::InvalidConsumer)?;
            if !seen.insert(key) {
                return Err(E::DuplicateChain(row.chain.clone()));
            }
            if !ALL_CHAINS.contains(&row.chain) {
                return Err(E::UnknownChain(row.chain.clone()));
            }
            let canonical = chain_family_for(&row.chain);
            if row.family != canonical {
                return Err(E::LossyFamily {
                    chain: row.chain.clone(),
                    declared: row.family.clone(),
                    canonical,
                });
            }
            if row.evidence.len() > 32
                || row
                    .evidence
                    .iter()
                    .any(|r| r.trim().is_empty() || r.len() > 2048)
            {
                return Err(E::InvalidEvidenceReference);
            }
            if row.maturity.requires_evidence() && row.evidence.is_empty() {
                return Err(E::OverstatedMaturity {
                    chain: row.chain.clone(),
                    maturity: row.maturity,
                });
            }
        }
        if require_complete {
            for chain in ALL_CHAINS {
                if !self.chains.iter().any(|row| row.chain == *chain) {
                    return Err(E::MissingChain(chain.clone()));
                }
            }
        }
        Ok(())
    }
}

/// Repositories that must negotiate this contract.
pub const CAPABILITY_CONSUMER_REPOSITORIES: &[&str] = &[
    "Conxian/conxius-enclave-sdk",
    "Conxian/conxian-nexus",
    "Conxian/conxian-gateway",
    "Conxian/conxius-wallet",
    "Conxian/conxius-platform",
];

/// Starting declaration for a consumer: every canonical chain at `known`, no claim.
pub fn consumer_declaration_template(consumer: &str) -> ConsumerCapabilityDeclaration {
    ConsumerCapabilityDeclaration {
        consumer: consumer.to_string(),
        schema_version: CAPABILITY_SCHEMA_VERSION,
        taxonomy_version: CHAIN_TAXONOMY_VERSION.into(),
        trust_root: Chain::Bitcoin,
        universal_chain: true,
        native_conxian_token: false,
        chains: known_chains()
            .into_iter()
            .map(|row| ConsumerChainDeclaration {
                chain: row.chain,
                family: row.family,
                maturity: MaturityState::Known,
                evidence: Vec::new(),
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest() -> CapabilityManifest {
        CapabilityManifest {
            schema_version: 1,
            taxonomy_version: CHAIN_TAXONOMY_VERSION.into(),
            repository: "Conxian/conxian-gateway".into(),
            revision: "439882ce760f4198ebfcba4b2b54c66b9b1ea991".into(),
            trust_root: Chain::Bitcoin,
            universal_chain: true,
            native_conxian_token: false,
            observed_at: 100,
            expires_at: 200,
            operations: vec![OperationCapability {
                chain: Chain::Ethereum,
                network: "sepolia".into(),
                operation: CapabilityOperation::Observe,
                runtime_state: RuntimeState::Unavailable,
                evidence: CapabilityEvidence {
                    api: EvidenceState::Evidenced,
                    implementation: EvidenceState::Partial,
                    integration: EvidenceState::NotEvidenced,
                    independent_review: EvidenceState::NotEvidenced,
                    production_support: ProductionSupport::Unsupported,
                    references: vec![],
                },
            }],
        }
    }

    #[test]
    fn taxonomy_preserves_every_canonical_chain() {
        let rows = known_chains();
        let unique: BTreeSet<_> = rows
            .iter()
            .map(|r| serde_json::to_string(&r.chain).unwrap())
            .collect();
        assert_eq!(rows.len(), ALL_CHAINS.len());
        assert_eq!(rows.len(), unique.len());
        assert!(rows.iter().any(|r| r.chain == Chain::Solana));
    }

    #[test]
    fn exact_non_bitcoin_observation_can_be_declared_without_production_support() {
        let value = manifest();
        assert_eq!(value.validate_at(150), Ok(()));
        assert_eq!(
            serde_json::from_str::<CapabilityManifest>(&serde_json::to_string(&value).unwrap())
                .unwrap(),
            value
        );
    }

    #[test]
    fn rejects_incompatible_stale_future_unbounded_and_duplicate_manifests() {
        let mut value = manifest();
        value.schema_version = 2;
        assert_eq!(
            value.validate_at(150),
            Err(CapabilityManifestError::IncompatibleVersion)
        );
        value = manifest();
        assert_eq!(
            value.validate_at(200),
            Err(CapabilityManifestError::InvalidLifetime)
        );
        assert_eq!(
            value.validate_at(99),
            Err(CapabilityManifestError::InvalidLifetime)
        );
        value.expires_at = u64::MAX;
        assert_eq!(
            value.validate_at(150),
            Err(CapabilityManifestError::InvalidLifetime)
        );
        value = manifest();
        value.operations.push(value.operations[0].clone());
        assert_eq!(
            value.validate_at(150),
            Err(CapabilityManifestError::DuplicateOperation)
        );
    }

    #[test]
    fn healthy_status_alone_cannot_establish_production_support() {
        let mut value = manifest();
        value.operations[0].runtime_state = RuntimeState::Healthy;
        value.operations[0].evidence.production_support = ProductionSupport::ProductionSupported;
        assert_eq!(
            value.validate_at(150),
            Err(CapabilityManifestError::UnqualifiedProductionClaim)
        );
    }

    #[test]
    fn rejects_lossy_family_aliases_unknown_fields_token_claims_and_invalid_networks() {
        let value = serde_json::to_string(&manifest()).unwrap();
        assert!(serde_json::from_str::<CapabilityManifest>(
            &value.replace("\"ethereum\"", "\"evm\"")
        )
        .is_err());
        assert!(serde_json::from_str::<CapabilityManifest>(&value.replacen(
            '{',
            "{\"unknown\":true,",
            1
        ))
        .is_err());
        let mut parsed = manifest();
        parsed.native_conxian_token = true;
        assert_eq!(
            parsed.validate_at(150),
            Err(CapabilityManifestError::ArchitectureMismatch)
        );
        parsed = manifest();
        parsed.operations[0].network.clear();
        assert_eq!(
            parsed.validate_at(150),
            Err(CapabilityManifestError::InvalidNetwork)
        );
    }
}
