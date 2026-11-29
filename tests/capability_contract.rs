use lib_conxian_core::capability::{
    capability_contract, capability_contract_json, consumer_declaration_template, known_chains,
    known_identifier_contract, known_identifier_contract_json, CapabilityManifestError,
    ConsumerCapabilityDeclaration, ConsumerDeclarationError, MaturityState, ALL_MATURITY_STATES,
    CAPABILITY_CONSUMER_REPOSITORIES,
};
use lib_conxian_core::control_model::{Chain, ChainFamily, ALL_CHAINS, ALL_CHAIN_FAMILIES};

fn fixture_path(repository: &str) -> std::path::PathBuf {
    let name = repository.rsplit('/').next().unwrap();
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/capability/consumers")
        .join(format!("{name}.json"))
}

fn declaration() -> ConsumerCapabilityDeclaration {
    consumer_declaration_template("Conxian/conxian-gateway")
}

#[test]
fn published_artifact_matches_the_generated_contract() {
    assert_eq!(
        capability_contract_json(),
        known_identifier_contract_json(),
        "data/capability/v1.json is stale; regenerate with \
         `cargo run --example capability_contract -- --write`"
    );
}

#[test]
fn embedded_artifact_covers_every_canonical_chain_and_family() {
    let contract = capability_contract().expect("checked-in contract must validate");
    assert_eq!(contract.chains.len(), ALL_CHAINS.len());
    assert_eq!(contract.families.len(), ALL_CHAIN_FAMILIES.len());
    assert_eq!(contract.chains, known_chains());
    assert_eq!(contract.maturity_states, ALL_MATURITY_STATES);
    assert_eq!(contract.trust_root, Chain::Bitcoin);
    assert!(contract.universal_chain);
    assert!(!contract.native_conxian_token);
}

#[test]
fn a_stale_embedded_artifact_is_rejected_not_trusted() {
    let mut contract = known_identifier_contract();
    contract.chains.pop();
    assert_eq!(
        contract.validate(),
        Err(CapabilityManifestError::StaleArtifact)
    );

    let mut contract = known_identifier_contract();
    contract.families.pop();
    assert_eq!(
        contract.validate(),
        Err(CapabilityManifestError::StaleArtifact)
    );

    let mut contract = known_identifier_contract();
    contract.taxonomy_version = "0.9.0".into();
    assert_eq!(
        contract.validate(),
        Err(CapabilityManifestError::IncompatibleVersion)
    );
}

#[test]
fn consumer_fixtures_match_the_template_and_validate() {
    for repository in CAPABILITY_CONSUMER_REPOSITORIES {
        let path = fixture_path(repository);
        let source = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("{} must exist: {error}", path.display()));
        let mut expected = serde_json::to_string_pretty(&consumer_declaration_template(repository))
            .expect("template is serializable");
        expected.push('\n');
        assert_eq!(
            source,
            expected,
            "{} is stale; regenerate with \
             `cargo run --example capability_contract -- --write`",
            path.display()
        );
        let parsed: ConsumerCapabilityDeclaration =
            serde_json::from_str(&source).expect("fixture must deserialize");
        assert_eq!(parsed.consumer, *repository);
        assert_eq!(parsed.validate(), Ok(()));
        assert_eq!(parsed.validate_complete(), Ok(()));
    }
}

#[test]
fn rejects_missing_stale_lossy_and_overstated_declarations() {
    let mut missing = declaration();
    missing.chains.retain(|row| row.chain != Chain::Solana);
    assert_eq!(missing.validate(), Ok(()));
    assert_eq!(
        missing.validate_complete(),
        Err(ConsumerDeclarationError::MissingChain(Chain::Solana))
    );

    let mut stale = declaration();
    stale.taxonomy_version = "0.9.0".into();
    assert_eq!(
        stale.validate(),
        Err(ConsumerDeclarationError::StaleTaxonomyVersion)
    );

    let mut lossy = declaration();
    let row = lossy
        .chains
        .iter_mut()
        .find(|row| row.chain == Chain::Stacks)
        .unwrap();
    row.family = ChainFamily::Evm;
    assert_eq!(
        lossy.validate(),
        Err(ConsumerDeclarationError::LossyFamily {
            chain: Chain::Stacks,
            declared: ChainFamily::Evm,
            canonical: ChainFamily::Anchor,
        })
    );

    let mut overstated = declaration();
    overstated.chains[0].maturity = MaturityState::ProductionSupported;
    assert_eq!(
        overstated.validate(),
        Err(ConsumerDeclarationError::OverstatedMaturity {
            chain: overstated.chains[0].chain.clone(),
            maturity: MaturityState::ProductionSupported,
        })
    );

    let mut duplicated = declaration();
    duplicated.chains.push(duplicated.chains[0].clone());
    assert_eq!(
        duplicated.validate(),
        Err(ConsumerDeclarationError::DuplicateChain(
            duplicated.chains[0].chain.clone()
        ))
    );
}

#[test]
fn rejects_family_aliases_unknown_fields_and_token_claims() {
    let source = serde_json::to_string(&declaration()).unwrap();
    assert!(
        serde_json::from_str::<ConsumerCapabilityDeclaration>(
            &source.replace("\"stacks\"", "\"bitcoin_sidechain\"")
        )
        .is_err(),
        "a family alias is not a chain identifier"
    );
    assert!(
        serde_json::from_str::<ConsumerCapabilityDeclaration>(&source.replacen(
            '{',
            "{\"unknown\":true,",
            1
        ))
        .is_err(),
        "unknown fields must be rejected"
    );

    let mut token = declaration();
    token.native_conxian_token = true;
    assert_eq!(
        token.validate(),
        Err(ConsumerDeclarationError::ArchitectureMismatch)
    );
}
