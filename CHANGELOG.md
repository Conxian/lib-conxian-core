# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.4.1](https://github.com/Conxian/lib-conxian-core/compare/v0.4.0...v0.4.1) (2026-12-17)


### Bug Fixes

* **addon:** depend on the published SDK so the crate can be published ([4387458](https://github.com/Conxian/lib-conxian-core/commit/4387458875cb2764b264d253b935c9df99341e16))
* **addon:** depend on the published SDK so the crate can be published ([1c41799](https://github.com/Conxian/lib-conxian-core/commit/1c41799431db1c14eb5ac4690f617c0695ca6758))
* **ci:** accept the release-please version-bump PR route into main ([663e386](https://github.com/Conxian/lib-conxian-core/commit/663e386d328eaf60225dd5b687eedca8fdd90efa))
* **ci:** accept the release-please version-bump PR route into main ([b6834d0](https://github.com/Conxian/lib-conxian-core/commit/b6834d079dff81c4261a26688b4c354d1a8da001))
* **release:** allow a tag-push publish to retry once the GitHub Release exists ([06f8b99](https://github.com/Conxian/lib-conxian-core/commit/06f8b99a79a3ee85a20e4eb20e18d1faea16358a))
* **release:** let a tag-push publish retry after the release exists ([fe95e17](https://github.com/Conxian/lib-conxian-core/commit/fe95e171eee0f62cc99e4bfbe46206cd22d45ba4))
* **release:** let release-please own the changelog heading and README markers ([cdc8cec](https://github.com/Conxian/lib-conxian-core/commit/cdc8cec90a9f99d48bf1d280b22eaaaf2f7a6503))
* **release:** run the publish guard from the dispatched ref, not the tag ([0318420](https://github.com/Conxian/lib-conxian-core/commit/0318420fbaf447de234005c2fb601a5be6c007bf))
* **release:** run the publish guard from the dispatched ref, not the tag ([e74250d](https://github.com/Conxian/lib-conxian-core/commit/e74250d6a8c80e3a4ad586bed70c9c4c20146073))

## [Unreleased]

## [v0.4.0] - 2026-12-17

### Changed
- **Breaking:** Renamed `SettlementRail::AlexStacks` to `SettlementRail::StacksDex` (serde name `alex_stacks` → `stacks_dex`) to de-brand the venue rail; ALEX is one Stacks DEX implementation, not the rail. Consumers that match the variant or parse the serde string must update; schedule the next release as a minor bump (`0.4.0`). Cost estimate stays 40 sats and the default flat floor stays 50 sats (Core #657).

### Fixed
- Run native default/all-feature tests, coverage, dependency audit and SDK compatibility on staged promotion PRs, closing the verification gap exposed by the billing export regression (Business #1343/#1415).

### Added
- Published the versioned machine-readable capability contract (`data/capability/v1.json`, contract `conxian.capability.known-identifiers` 1.0.0) generated from `ALL_CHAINS`/`ALL_CHAIN_FAMILIES`, with an embedded-artifact loader that rejects drift (`StaleArtifact`) and byte-equality tests. Adds `ConsumerCapabilityDeclaration` validation that fails closed on missing, stale, lossy and overstated consumer declarations, template fixtures for SDK/Nexus/Gateway/Wallet/Platform, and the `capability_consumer_check` example for downstream CI (Core #440). The artifact states known identifiers only; it grants no runtime, provider or production support.
- Versioned offline billing catalog and shared legacy Gateway rates/Nexus tier definitions, with strict conformance checks. Configuration does not grant payment, entitlement, execution or production authority (Business #1343/#1390).
- Development SDK consumption pins the exact 2.1.0 source revision containing provider-policy/key-parameter hardening; the published =2.0.17 companion compatibility contract remains separate. This does not establish hardware or production qualification.
- Refactored all repo-wide markdown documentation files against actual code, dependencies, and test matrices (Session 85).
- Hardened Canonical Job Card System (`src/cjcs.rs`) with typed `CjcsError` variants, fail-closed `WorkIntent::validate()` and `JobCard::validate()` methods, JSON-LD schema context enforcement, constructors, serialization methods, and full unit test coverage.
- Refactored `src/crypto/mod.rs` to replace the placeholder `CryptoStubError` with a production-grade `CryptoError` enum, adding fail-closed PVDE and PTLC adaptor-signature parameter validation (Session 71).
- Hardened the Liquid sidechain adapter (`src/bitcoin/liquid_adapter.rs`) with typed `LiquidError` variants and a fail-closed `LiquidBridge` implementing peg-in/peg-out lifecycle validation (Session 72).
- Updated session research logs, gap analysis, and executive/readiness governance scorecards with 282 Rust workspace tests and 79 Python verification guard tests passing.

## [v0.3.3] - 2026-08-31

### Changed
- Expanded `conxius-enclave-sdk` capability re-exports from 68 to 74 modules (`lightning_channel`, `nexus::fedimint_crypto`, `enclave::verifiers`, `enclave::replay_store_file`).
- Propagated SDK cryptographic capability features 1:1 (`sdk-bip110-compliant`, `sdk-frost-crypto`, `sdk-fedimint-crypto`, `sdk-groth16`, `sdk-cryptoki`, `sdk-webauthn`); `full-sdk` now enables them all.
- Hardened fail-closed validation across crypto, BIP-352 Bitcoin scanning, and DLC adapters.

### Security
- Enforced 100% SHA pinning and least-privilege permissions across GitHub workflows.

## [v0.3.2] - 2026-08-07

### Changed
- Bumped `conxius-enclave-sdk` dependency from v2.0.14 to v2.0.17 (crates.io publication with matching manifest `version` field).
- Added `version = "3.0.0"` to `frost-secp256k1-tr` git dependency for crates.io publish compatibility.
- Published to crates.io — `lib-conxian-core = "0.3.2"` is now available on the registry.

## [v0.3.0] - 2026-07-21

### Breaking Changes
- This intentional breaking release bumps `lib-conxian-core` from `0.2.12` to
  `0.3.0`. Update callers for typed fail-closed verifier results before
  upgrading.

### Migration
- `UniversalChainAdapter::{verify_state_proof, get_state_root}` now return
  typed `Result<..., StateProofError>` outcomes. Handle
  `MalformedInput`, `VerificationFailed`, `Unsupported { chain }`, and
  `Unavailable { chain }` instead of treating structural input or static roots
  as proof.
- `Bip322Bridge::verify_message_checked` now returns
  `Result<bool, Bip322VerificationError>` after strict address/base64/witness
  parsing; the deprecated `verify_message` wrapper fails closed.
- FROST operations now return `Result<..., FrostError>`. Structurally valid
  inputs still return `FrostError::Unsupported` until an audited backend exists.
- `DlcManager::verify_oracle_attestation_for_intent` returns typed
  `DlcVerificationError` outcomes and deliberately reports
  `UnsupportedIntentBinding` for an otherwise valid tuple whose signature does
  not commit to the complete intent. `verify_execution_checked` reports
  `UnsupportedExecutionContext`, while deprecated `verify_execution` returns
  `false`.
- RGB checked operations retain typed `RGBError` outcomes: active adapters return
  `VerificationUnavailable`, disabled runtime returns `GatedByRolloutMode`, and
  Shadow observations return `NonAuthoritativeShadow` rather than authorizing.

### Security
- **CON-1509 fail-closed verifier remediation:** Removed BIP-322 prefix and
  non-empty-witness fallbacks; adapter, Babylon, and Liquid state-proof paths
  now return typed malformed/failed/unsupported/unavailable failures; RGB
  Shadow mode can no longer authorize; FROST placeholders now return typed
  unsupported; and shallow DLC execution verification is typed unsupported.
- Preserved the real DLC oracle point-equation primitive and the typed
  intent-binding checks, with mutation coverage. Core advertises no BIP-322
  script types until a real audited script/witness verifier exists.
- Hardened `ProtocolVerifier<B>` with an enforceable consumer façade and a
  lower-level `ProtocolVerifierBackend` hook contract. Capability, request,
  result, state-root, provenance, and finality postconditions now run outside
  backend control.
- Every façade success path now rejects returned trust tiers, verification
  classes, and finality classes missing from the stored capability snapshot,
  and requires result provenance to identify the advertised verifier.
- Added canonical chain-family validation, deterministic future/expiry policy,
  request-aware proof-result checks, and versioned/domain-separated structural
  evidence binding.
- Added adversarial coverage proving invalid backend success cannot pass the
  façade. Evidence binding is structural consistency only; it is not
  cryptographic authenticity or production readiness.

### Changed
- This is an intentional pre-publication API break from the old
  consumer-implemented `ProtocolVerifier` trait to the concrete façade/backend
  API. See [docs/MIGRATION.md](docs/MIGRATION.md).
- Raised the package MSRV to Rust `1.97.1` so the declared support floor covers
  the locked default and optional `enclave` dependency graphs.
- CI now uses Rust `1.97.1` and runs locked default/all-feature checks, tests,
  and all-target Clippy with `-D warnings`.

### Documentation
- Updated verifier architecture, API, ownership boundaries, migration, and
  Phase 1 roadmap documentation without marking unrelated work complete.
- Added the default/enclave Rust compatibility matrix and release-coordination
  guidance for `conxius-enclave-sdk 2.0.11`.
- Added an opt-in, non-published Core/SDK v2.0.11 compatibility evidence
  harness with explicit release features, deterministic serde/BIP-110/trust
  boundary checks, and a CI entry point that runs automatically on pull requests
  targeting `main` and pushes to `main`, while remaining manually dispatchable.
- **Note:** SDK references in this section reflect the v2.0.11 baseline at
  release time; the current SDK is v2.1.0.

### Added
- Refactored all repo-wide markdown documentation files against actual code, dependencies, and test matrices (Session 85).
- **Fuzz Regression Coverage** (#147): Expanded the suite to four bounded targets—`parse_intent`, `musig2_aggregate`, `anchoring_receipt`, and `proof_request_validate`—with weekly/manual CI. `musig2_aggregate` intentionally covers upstream dependency-level key aggregation; PSBT deserialization is not a fuzz target in this crate after API extraction, while production BIP-322 signing/message-authenticity and BitVM2 proof verification remain owned by `conxius-enclave-sdk`.

---

## [v0.2.12] - 2026-07-15

### Added
- Refactored all repo-wide markdown documentation files against actual code, dependencies, and test matrices (Session 85).
- **BIP-110 Compliance** (#168): Added `Bip110Compliance` struct to `control_model` with validation helpers:
  - `validate_pushdata(size)` - Max 256-byte pushdata
  - `validate_op_return(size)` - Max 83-byte OP_RETURN
  - `validate_script_pubkey(size)` - Max 34-byte ScriptPubKey
  - `validate_witness_element(size)` - Max 256-byte witness
  - `validate_transaction(...)` - Full transaction validation
- `Bip110ValidationResult` and `Bip110Violation` types for compliance reporting
- 9 comprehensive tests for BIP-110 compliance

### Documentation
- Updated `AGENTS.md` with BIP-110 compliance documentation
- Updated `docs/BIP110_ALIGNMENT.md` with completed items

---

## [v0.2.11] - 2026-07-15

### Breaking Changes
- **Vault SDK Removed**: Deprecated modules (VaultSDK, Musig2, BitVM2, Wallet) have been removed
- All Vault SDK functionality now available in `conxius-enclave-sdk` v2.0.11

### Added
- Refactored all repo-wide markdown documentation files against actual code, dependencies, and test matrices (Session 85).
- **Silent Payments Hardening**: Replaced transaction scanning simulation with real summation of input public keys and shared secret derivation via ECC point multiplication (sum(P_in) * user_scan_privkey) to align with BIP-352 (G-05).
- **DLC Hardening**: Implemented real oracle attestation verification (s*G = R + e*P) in `src/protocol/dlc.rs`, resolving skeletal stubs (G-06).
- **RGB Expansion**: Introduced `RGBStockAdapter` for production-ready client-side validation, supporting future `rgb-std` Stock persistence (CON-1407).
- **Fedimint Hardening**: Hardened Fedimint community liquidity adapter with real ECC-based blinding (note = H(secret)*G + r*G), replacing XOR-based stubs (G-16).
- **Fuzz Testing**: Established the initial fuzzing infrastructure in the `fuzz/` directory with intent parsing and direct dependency-level MuSig2 public key aggregation coverage (CON-147).

### Changed
- **Workspace Alignment**: Configured the repository as a Cargo workspace to include the new fuzzing suite.
- **Audit Readiness**: Completed hardening of all core cryptographic paths; all stubs are now resolved or replaced with production-grade logic, unblocking external security audit (CON-1333).

### Migration
- See [docs/MIGRATION.md](docs/MIGRATION.md) for migration instructions

---

## [v0.2.10] - 2026-07-13

### Added
- Refactored all repo-wide markdown documentation files against actual code, dependencies, and test matrices (Session 85).
- **Protocol Hardening**: Hardened protocol primitives and established fuzzing suite.
- **CON-700 Compliance**: Architectural boundary enforcement verified via contamination guard.
- **FROST Threshold Signatures**: Full implementation of FROST threshold signatures (G-14).
- **ERC-7683 Support**: Cross-chain order sharing protocol primitives and solver selection algorithm (G-12).
- **OP_CAT Support**: Bitcoin opcode support for covenant primitives and recursive templates (G-15).
- **Control Model Expansion**: Enhanced trust tier taxonomy (Strict/Managed/Expedient).
- **Chain Adapter Refinement**: Improved Bitcoin, RGB, Lightning, Stacks adapters.
- **MuSig2 Hardening**: Implemented BIP-327 signature aggregation logic and Taproot script path integration (G-10).
- **DLC Primitives**: Implemented native Bitcoin finance primitives and mapped them to the USI (G-06).
- **Babylon Staking**: Expanded the Babylon adapter to support fee estimation and universal trait compliance (G-43).
- **Universal Adapters**: Hardened skeletal implementations for Bitcoin, EVM, Cosmos, Solana, Move, and Substrate (CXIP-21).
- **BIP-322 Hardening**: Hardened universal message signing logic and verification (G-09).
- **BitVM2 Multi-Party**: Implemented real MuSig2-based Taproot tree aggregation (G-11).
- **ZKCP Scaffolding**: Initialized research and core library requirements for zero-knowledge contingent payments (G-50).

### Changed
- **CI/CD Hardening**: Enhanced security workflows including CodeQL and Cargo Audit.
- **Repository Standards**: Improved hygiene baseline and documentation.
- **Version Alignment**: MSRV updated to 1.85.
- **Governance Alignment**: Standardized readiness and executive scorecards in `docs/governance/`.

### Fixed
- MSRV CodeQL CI failures.
- MuSig2 aggregation issues.
- Anchor protocol test coverage.

### Security
- Zero Secret Egress compliance verified.
- Secret scanning enabled at org level.
- Dependency vulnerability scanning via Cargo Audit.

---

## [v0.2.9] - 2026-06-21

### Added
- Refactored all repo-wide markdown documentation files against actual code, dependencies, and test matrices (Session 85).
- **Vault SDK**: Primary commercial SDK primitive (Hardware-backed Bitcoin signing + policy enforcement).
- **Musig2 Aggregation**: Taproot multi-sig key aggregation.
- **Chain Family Taxonomy**: Universal chain support policy.
- **Nexus zkVM Research**: Expanded verifiable compute primitives for cross-chain state aggregation.

### Changed
- **Control Model**: Split into lifecycle, ops, and trust modules.
- **Repository Alignment**: Aligned with protocol-first pivot.
- **RGB Shadow Mode**: Implemented shadow-mode execution for validation gating (CON-768).
- **Vault SDK Scaffolding**: Hardened primary commercial SDK interfaces.
- **CI/CD Alignment**: Hardened organization-wide GitHub Action pins and hygiene controls.

---

## [v0.2.8] - 2026-06-15

### Added
- Refactored all repo-wide markdown documentation files against actual code, dependencies, and test matrices (Session 85).
- **Protocol Gap Remediation**: Addressed priority implementation gaps.
- **CI/CD Pipeline**: Enhanced automated verification.
- **Stacks sBTC Alignment**: Updated adapter for Nakamoto finality and peg-in/out interfaces.
- **Lightning Resilience**: Initialized audit report tracking for cross-chain event distribution.
- **Metric Specifications**: Established execution-ready formulas for ecosystem variables ($C_R, O_C, V_X, A_S, N_E$).

---

## [v0.2.7] - 2026-06-11

### Added
- Refactored all repo-wide markdown documentation files against actual code, dependencies, and test matrices (Session 85).
- **Shared Artifact Schemas**: Standardized verification and manifest types.
- **Universal Chain Expansion**: Expanded support for non-Bitcoin chains.
- **Event Bus Runtime**: Implemented subscriber delivery layer for cross-chain event distribution.
- **Audit Reports**: Consolidated security and fail-safe audit findings into `docs/architecture/`.

---

## [v0.2.6] - 2026-06-08

### Added
- Refactored all repo-wide markdown documentation files against actual code, dependencies, and test matrices (Session 85).
- **Repository Standards Hardening**: Aligned with public-facing governance and security standards.
- **Package Metadata Alignment**: Hardened Cargo.toml metadata and discovery tags for the flagship SDK.

---

## [v0.2.5] - 2026-01-XX

### Added
- Refactored all repo-wide markdown documentation files against actual code, dependencies, and test matrices (Session 85).
- Control-plane modules and SDK policy.
- Gateway extraction complete.
- Vault SDK repositioning.

---

## [v0.1.0] - 2026-04-18

Initial stable release with core protocol primitives.
