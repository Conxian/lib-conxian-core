# Rust and Feature Compatibility

> **Current:** Core `0.4.1`; Core `rust-version = "1.100.0"`; root optional
> `conxius-enclave-sdk` pin `2.1.0` (rev `5b07d5d`); companion adapter
> `lib-conxian-core-enclave` pin `=2.0.17`.

## Supported package floor

`lib-conxian-core` declares `rust-version = "1.100.0"`. Rust `1.100.0` is the
explicit toolchain used by CI. This is a package-wide floor: Cargo exposes one
`rust-version`, so it applies to the default and optional feature sets alike.

| Surface | Feature selection | Supported Rust | Locked dependency evidence |
| --- | --- | --- | --- |
| Package | Any published feature set | `1.100.0+` | Package metadata establishes the single supported floor. |
| Default graph | `default = []` | `1.100.0+` | Floor shared across every feature set. |
| Optional SDK graph | `enclave`, category features, or `full-sdk` | `1.100.0+` | Root SDK `v2.1.0` declares `rust-version = "1.98.1"`; the Core floor still applies. |

The default graph may have a lower transitive minimum than the package floor,
but Rust versions below `1.100.0` are not supported for this crate release. CI
runs locked `check`, `test`, and all-target `clippy -D warnings` coverage for
both the default and all-feature graphs.

## Optional enclave SDK coordination

The root SDK features select `conxius-enclave-sdk` Git tag `v2.1.0`, locked to
commit `5b07d5d0687b2888fca3325143e4ff762f360369`. The tag's manifest reports
package `version = "2.1.0"` and `rust-version = "1.98.1"`. Hardware-backed
signing, attestation, and policy behavior remain owned by that SDK; this crate
exposes only the optional dependency and public re-export paths.

The separate companion adapter `addons/lib-conxian-core-enclave` targets the
exact published `conxius-enclave-sdk =2.0.17` API and keeps Core's default
features SDK-independent.

When upgrading `conxius-enclave-sdk`:

1. Review the SDK's declared MSRV and resolved transitive graph (Alloy, ruint).
2. Keep `Cargo.toml`, CI's toolchain, this matrix, and release notes synchronized.
3. Run locked default and all-feature `check`, `test`, and all-target `clippy -D warnings`.

## SDK compatibility harness (historical baseline)

The opt-in harness at `tests/sdk-compat` was aligned to the `v2.0.17` companion
API. It remains compile-time/offline evidence for the adapter-owned trust-tier
mapping, serde round trips, BIP-110 preflight fixtures, and fail-closed policy
checks. It does not claim production signing, settlement, hardware attestation,
WASM readiness, or unconditional SDK support.

### Evidence baseline (v2.0.17 harness)

| Surface | Exact baseline |
| --- | --- |
| Core package | `lib-conxian-core` `0.4.1` |
| Core Rust floor | `1.100.0` (CI and harness) |
| Companion SDK baseline | `conxius-enclave-sdk` `2.0.17` |
| Companion SDK tag | `v2.0.17` at commit `150804eb62489e5fa971349d95aab03640a2a156` |
| Root optional SDK | `conxius-enclave-sdk` `2.1.0` at commit `5b07d5d0687b2888fca3325143e4ff762f360369` |
| SDK declared Rust floor | `1.98.1` (SDK 2.1.0 manifest) |

The harness's direct SDK `2.0.17` dependency is the companion compatibility
baseline; it is distinct from the root optional `2.1.0` pin. The harness has no
network, database, credential, hardware, real-key, or secret-material path. SDK
mock/dev features are never forwarded through Core's production features.

### What the evidence proves—and what it does not

The harness provides compile-time and deterministic offline evidence for:

- adapter-owned Core signing-tier requirements for SDK `v2.0.17` rail
  `TrustTier` (`Strict`/`Managed`/`Expedient` require `T1`/`T2`/`T3` or stronger;
  SDK `T4` is observation-only);
- serde round trips for trust types, signing/attestation DTOs, and BIP-110 fixtures;
- Core canonical BIP-110 limits paired with the SDK's `MempoolPolicy` in a
  test-local record; non-canonical policies fail closed;
- deterministic Core signer and BIP-110 fixture boundaries.

The trust mapping is an adapter-owned policy check, not an SDK/Core enum
mutation. The `v2.0.17` SDK exposes no BIP-110 module, validator, or
`bip110_compliant` feature, so the local record is not an SDK enforcement claim.

This artifact does **not** claim production signing, settlement, hardware
attestation, WASM readiness, unconditional SDK production support, cryptographic
correctness, or downstream runtime adoption.

### Unresolved production gates

- SDK #194 — align SDK policy types with Core control-model contracts
- SDK #195 — enforce hardware-backed signing and mandatory attestation
- SDK #198 — fail closed CCTP, account abstraction, asset metadata
- SDK #200 — harden WASM secret boundary and runtime evidence
- SDK #202 — complete independent security review and release acceptance

SDK #196 closed 2026-07-21 and is not an unresolved gate. Core tracking: CON-1496,
Core #173, CON-1505.

## Companion adapter crate

`addons/lib-conxian-core-enclave` targets the Git-tagged `conxius-enclave-sdk
v2.0.17` release (published as `2.0.17`). It is a separate workspace member so
Core's default graph stays SDK-independent and no SDK-to-Core dependency exists.

| Surface | Feature selection | SDK target | Effective Rust | Default bypass |
| --- | --- | --- | --- | --- |
| `lib-conxian-core-enclave` | Workspace member; no flags | `v2.0.17` | `1.100.0+` | None |
| Core SDK features | Optional direct dependency | `v2.1.0` at `5b07d5d` | `1.100.0+` | None |
