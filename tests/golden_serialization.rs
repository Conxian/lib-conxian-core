mod support;

use lib_conxian_core::signing::{
    AddressDerivationRequest, SignRequest, SignResponse, UniversalChainSigner, VerificationRequest,
    VerificationResult, UNIVERSAL_CHAIN_SIGNER_API_VERSION,
};
use lib_conxian_core::verifier::PROTOCOL_VERIFIER_EVIDENCE_BINDING_VERSION;
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use support::{
    assert_json_round_trip, load_fixture, load_fixture_value, load_manifest, DeterministicSigner,
    SignerResponseMode,
};

const LEGACY_BOUNDARY_FIXTURES: [&str; 3] = [
    "adapter_contracts.json",
    "signing_boundary.json",
    "verifier_boundary.json",
];

#[derive(Debug, Deserialize)]
struct SigningSuccessFixture {
    schema_version: u16,
    contract: String,
    api_version: u16,
    cases: Vec<SigningSuccessCase>,
}

#[derive(Debug, Deserialize)]
struct SigningSuccessCase {
    id: String,
    request: SignRequest,
    response: SignResponse,
    verification_request: VerificationRequest,
    verification_result: VerificationResult,
}

fn normalized_manifest_outcome(file: &str, fixture: &Value, case: &Value) -> &'static str {
    let case_id = case["id"].as_str().unwrap_or("<missing case id>");

    match file {
        "signing_success.json" => {
            assert!(
                case["response"].is_object() && case["verification_result"].is_object(),
                "fixture case {case_id} in {file} must record response and verification_result"
            );
            "success"
        }
        "signing_failures.json" | "verifier_failures.json" => {
            assert!(
                case["expected_error"]
                    .as_str()
                    .is_some_and(|error| !error.is_empty()),
                "fixture case {case_id} in {file} must record a non-empty expected_error"
            );
            "failure"
        }
        "verifier_success.json" => {
            let result_key = match case["kind"].as_str() {
                Some("proof") => "state_result",
                Some("finality") => "finality_result",
                Some(kind) => panic!(
                    "fixture case {case_id} in {file} has unknown success result kind {kind}"
                ),
                None => panic!("fixture case {case_id} in {file} is missing kind"),
            };
            assert!(
                fixture[result_key].is_object(),
                "fixture case {case_id} in {file} must map to top-level {result_key}"
            );
            "success"
        }
        "adapter_cases.json" => match case["kind"].as_str() {
            Some("bitcoin_tx_params" | "babylon_staking_intent") => {
                assert!(
                    case["expected"].is_object(),
                    "fixture case {case_id} in {file} must record expected adapter metadata"
                );
                "success"
            }
            Some("liquid_proof") => {
                assert!(
                    case["proof"].as_str().is_some() && case["malformed_proof"].as_str().is_some(),
                    "fixture case {case_id} in {file} must record both proof and malformed_proof"
                );
                "mixed"
            }
            Some("stacks_sbtc_intent") => {
                assert!(
                    case["expected"].is_object(),
                    "fixture case {case_id} in {file} must record expected sBTC outcomes"
                );
                "mixed"
            }
            Some("rgb_rollout") => {
                let rollout_cases = case["cases"].as_array().unwrap_or_else(|| {
                    panic!("fixture case {case_id} in {file} is missing rollout cases")
                });
                assert!(
                    !rollout_cases.is_empty()
                        && rollout_cases
                            .iter()
                            .all(|rollout_case| rollout_case["expected"].is_string()),
                    "fixture case {case_id} in {file} must record expected outcomes for every rollout case"
                );
                "mixed"
            }
            Some("dlc_intent") => {
                assert!(
                    case["expected_attestation"].is_boolean(),
                    "fixture case {case_id} in {file} must record expected_attestation"
                );
                "mixed"
            }
            Some(kind) => {
                panic!("fixture case {case_id} in {file} has unknown adapter kind {kind}")
            }
            None => panic!("fixture case {case_id} in {file} is missing kind"),
        },
        other => panic!("manifest references unsupported cases fixture {other}"),
    }
}

#[test]
fn signing_success_fixture_round_trips_and_passes_the_real_facade() {
    let fixture: SigningSuccessFixture = load_fixture("signing_success.json");
    assert_eq!(fixture.schema_version, 1);
    assert_eq!(fixture.contract, "universal_chain_signer");
    assert_eq!(fixture.api_version, UNIVERSAL_CHAIN_SIGNER_API_VERSION);
    let case = fixture
        .cases
        .into_iter()
        .find(|case| case.id == "signing.success.bitcoin_message")
        .expect("signing success case");

    assert_json_round_trip(&case.request);
    assert_json_round_trip(&case.response);
    assert_json_round_trip(&case.verification_request);
    assert_json_round_trip(&case.verification_result);

    let signer = DeterministicSigner::new(SignerResponseMode::Valid);
    assert_eq!(
        signer.capabilities().api_version,
        UNIVERSAL_CHAIN_SIGNER_API_VERSION
    );

    let response = signer
        .sign(&case.request)
        .expect("fixture signing succeeds");
    assert_eq!(response, case.response);

    let derivation_request = AddressDerivationRequest::new(
        case.request.target.clone(),
        case.request.algorithm,
        case.request.derivation.clone(),
    );
    let derived = signer
        .derive_address(&derivation_request)
        .expect("fixture address derivation succeeds");
    assert_eq!(derived.address, case.response.address);
    assert_eq!(derived.verification_key, case.response.verification_key);

    let verification = signer
        .verify_signature(&case.verification_request)
        .expect("fixture verification request succeeds");
    assert_eq!(verification, case.verification_result);

    let encoded = serde_json::to_string(&response).expect("response serializes");
    let decoded: SignResponse = serde_json::from_str(&encoded).expect("response deserializes");
    assert_eq!(decoded, case.response);

    let request_encoded = serde_json::to_string(&case.request).expect("request serializes");
    let request_decoded: SignRequest =
        serde_json::from_str(&request_encoded).expect("request deserializes");
    assert_eq!(request_decoded, case.request);
}
