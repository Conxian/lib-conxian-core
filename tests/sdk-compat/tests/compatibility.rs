use conxius_enclave_sdk::enclave::attestation::{AttestationLevel, AttestationReportType, DeviceIntegrityReport};
use conxius_enclave_sdk::enclave::{SignRequest as SdkSignRequest, SigningAlgorithm as SdkSigningAlgorithm};
use conxius_enclave_sdk::protocol::bitcoin::{FeeBumpStrategy as SdkFeeBumpStrategy, MempoolPolicy as SdkMempoolPolicy};
use conxius_enclave_sdk::protocol::rails::TrustTier as SdkTrustTier;
use lib_conxian_core::control_model::{validate_trust_tier_policy, TrustTier as CoreTrustTier, VerificationClass};
use lib_conxian_core::signing::{SignRequest as CoreSignRequest, SignResponse as CoreSignResponse, SigningOperation};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, PartialEq, Eq)]
enum BoundaryError {
    UnknownSdkTrustTier(String),
    InvalidSdkMempoolPolicy,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct SdkMempoolPolicyEvidence {
    min_relay_fee: u64,
    target_blocks: u32,
    fee_bump_strategy: SdkFeeBumpStrategy,
}

impl From<&SdkMempoolPolicy> for SdkMempoolPolicyEvidence {
    fn from(policy: &SdkMempoolPolicy) -> Self {
        Self {
            min_relay_fee: policy.min_relay_fee,
            target_blocks: policy.target_blocks,
            fee_bump_strategy: policy.fee_bump_strategy,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct BoundedPolicyEvidence {
    sdk_mempool_policy: SdkMempoolPolicyEvidence,
}

fn core_trust_tier_to_sdk(tier: &CoreTrustTier) -> SdkTrustTier {
    match tier {
        CoreTrustTier::Strict => SdkTrustTier::T1,
        CoreTrustTier::Managed => SdkTrustTier::T2,
        CoreTrustTier::Expedient => SdkTrustTier::T3,
        CoreTrustTier::ObserverOnly => SdkTrustTier::T4,
    }
}

fn sdk_trust_tier_to_core(tier: SdkTrustTier) -> CoreTrustTier {
    match tier {
        SdkTrustTier::T1 => CoreTrustTier::Strict,
        SdkTrustTier::T2 => CoreTrustTier::Managed,
        SdkTrustTier::T3 => CoreTrustTier::Expedient,
        SdkTrustTier::T4 => CoreTrustTier::ObserverOnly,
    }
}

fn parse_sdk_trust_tier(value: &str) -> Result<SdkTrustTier, BoundaryError> {
    match value {
        "T1" => Ok(SdkTrustTier::T1),
        "T2" => Ok(SdkTrustTier::T2),
        "T3" => Ok(SdkTrustTier::T3),
        "T4" => Ok(SdkTrustTier::T4),
        other => Err(BoundaryError::UnknownSdkTrustTier(other.to_string())),
    }
}

fn decode_sdk_mempool_policy(value: Value) -> Result<SdkMempoolPolicy, BoundaryError> {
    serde_json::from_value(value).map_err(|_| BoundaryError::InvalidSdkMempoolPolicy)
}

fn fixture(name: &str) -> Value {
    let contents = match name {
        "signing_boundary.json" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/signing_boundary.json"
        )),
        other => panic!("unknown Core fixture {other}"),
    };

    serde_json::from_str(contents).expect("Core fixture must be valid JSON")
}

#[test]
fn trust_tier_mapping_is_explicit_and_serde_round_trips() {
    let cases = [
        (CoreTrustTier::Strict, SdkTrustTier::T1),
        (CoreTrustTier::Managed, SdkTrustTier::T2),
        (CoreTrustTier::Expedient, SdkTrustTier::T3),
        (CoreTrustTier::ObserverOnly, SdkTrustTier::T4),
    ];

    for (core_tier, sdk_tier) in cases {
        assert_eq!(core_trust_tier_to_sdk(&core_tier), sdk_tier);
        assert_eq!(sdk_trust_tier_to_core(sdk_tier), core_tier);

        let core_json = serde_json::to_value(&core_tier).expect("Core trust tier serializes");
        let decoded_core: CoreTrustTier =
            serde_json::from_value(core_json).expect("Core trust tier deserializes");
        assert_eq!(decoded_core, core_tier);

        let sdk_json = serde_json::to_value(sdk_tier).expect("SDK trust tier serializes");
        let decoded_sdk: SdkTrustTier =
            serde_json::from_value(sdk_json).expect("SDK trust tier deserializes");
        assert_eq!(decoded_sdk, sdk_tier);
    }

    // The adapter maps representation only. Core's production policy still
    // rejects ObserverOnly independently of the SDK's T4 representation.
    assert!(validate_trust_tier_policy(
        CoreTrustTier::ObserverOnly,
        VerificationClass::LightClient,
    )
    .is_err());
}

#[test]
fn unknown_sdk_trust_tiers_fail_closed() {
    assert!(matches!(
        parse_sdk_trust_tier("T5"),
        Err(BoundaryError::UnknownSdkTrustTier(value)) if value == "T5"
    ));
    assert!(matches!(
        parse_sdk_trust_tier("observer_only"),
        Err(BoundaryError::UnknownSdkTrustTier(value)) if value == "observer_only"
    ));
    assert!(serde_json::from_str::<SdkTrustTier>(r#""T5""#).is_err());
}

#[test]
fn sdk_signing_and_attestation_dtos_round_trip_without_invoking_hardware() {
    let sdk_request = SdkSignRequest {
        algorithm: SdkSigningAlgorithm::EcdsaSecp256k1,
        message_hash: vec![0x11; 32],
        derivation_path: "m/84'/0'/0'/0/0".to_string(),
        key_id: "fixture-key".to_string(),
        taproot_tweak: None,
    };
    let encoded_request = serde_json::to_value(&sdk_request).expect("SDK request serializes");
    let decoded_request: SdkSignRequest =
        serde_json::from_value(encoded_request).expect("SDK request deserializes");
    assert_eq!(decoded_request.message_hash, sdk_request.message_hash);
    assert_eq!(decoded_request.derivation_path, sdk_request.derivation_path);
    assert_eq!(decoded_request.key_id, sdk_request.key_id);

    let report = DeviceIntegrityReport {
        report_version: 1,
        report_type: AttestationReportType::DeviceIntegrity,
        level: AttestationLevel::TEE,
        challenge_nonce: vec![1, 2, 3, 4],
        signature: vec![0; 64],
        attested_operation_public_key: vec![0xAA; 32],
        signer_key_binding: None,
        certificate_chain: vec![
            "fixture-public-key".to_string(),
            "CONCLAVE_ROOT_CA_V1".to_string(),
        ],
        timestamp: 1_000,
        extension_data: "fixture".to_string(),
        extensions: vec![],
    };
    let encoded_report = serde_json::to_value(&report).expect("SDK attestation serializes");
    let decoded_report: DeviceIntegrityReport =
        serde_json::from_value(encoded_report).expect("SDK attestation deserializes");
    assert_eq!(decoded_report.challenge_nonce, report.challenge_nonce);
    assert_eq!(decoded_report.signature, report.signature);
    assert_eq!(
        decoded_report.get_device_fingerprint(),
        report.get_device_fingerprint()
    );
    assert!(!decoded_report.verify(&[9, 9, 9]));
}
