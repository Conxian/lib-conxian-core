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

The SDK release's declared floor is distinct from the Core package floor:
every harness invocation runs with Rust `1.98.1` because it compiles the
current Core package. The harness's direct SDK `2.0.17` dependency is the
current published compatibility baseline; it matches the root package's
Git-tagged `v2.0.17` optional dependency.

### SDK feature matrix

The published/tagged v2.0.17 manifest was checked directly. Its exact features
are:

| SDK feature name | v2.0.17 status | Harness treatment |
| --- | --- | --- |
| `default` | Supported (`[]`) | Tested as the default SDK graph |
| `mock-cloud-enclave` | Supported (`[]`) | Tested only as an explicit opt-in evidence graph |
| `dev-attestation-bypass` | Supported (`[]`) | Tested only as an explicit non-production evidence graph |
| `development-simulators` | **Not present** | Documented as unsupported; never requested |

`all-supported` is a harness convenience feature that enables both supported
non-default SDK features. It is not an SDK feature name. The matrix covers Core
`default` and `enclave` against SDK `default`, `mock-cloud-enclave`,
`dev-attestation-bypass`, and their combined `all-supported` selection.

Run the complete matrix from the repository root with:

```text
cargo +1.98.1 fetch --locked
python3 scripts/run_sdk_compat.py --toolchain 1.98.1 --offline
```

The regular workspace `--all-features` CI job deliberately enables the
harness's `run` feature and exercises its DTO-only SDK feature checks. That is
a broad workspace smoke test, not a substitute for this dedicated eight-command
matrix.

The individual locked offline commands use the following shape (the script
expands the full Core/SDK matrix):

```text
cargo +1.98.1 test --offline --manifest-path tests/sdk-compat/Cargo.toml --locked \
  --no-default-features --features run,core-enclave,all-supported
```

The dedicated `.github/workflows/sdk-compat.yml` workflow runs for pull
requests targeting `main`, pushes to `main`, and manual dispatches. It first
acquires the locked dependency graph with `cargo +1.98.1 fetch --locked`, then
runs the eight matrix commands with Cargo's `--offline` flag. This proves the
matrix is network-independent at runtime after dependency acquisition; the
locked fetch step itself is the dependency-acquisition phase and may use the
network. Focused formatting and linting remain repository-local commands:

```text
cargo fmt --all -- --check
cargo +1.98.1 clippy --manifest-path tests/sdk-compat/Cargo.toml --tests \
  --locked --no-default-features --features run,core-enclave,all-supported -- -D warnings
```

### Dependency direction and ownership

```text
lib-conxian-core-sdk-compat (non-published, opt-in test evidence)
├── local lib-conxian-core 0.3.3
│   └── conxius-enclave-sdk Git tag v2.0.17 when a Core SDK feature is enabled
└── conxius-enclave-sdk =2.0.17 (direct evidence dependency)
```

The harness depends on both local Core and the exact SDK release; the SDK does
not depend on Core. This preserves the production ownership boundary and avoids
an SDK-to-Core dependency cycle. The harness has no network, database,
credential, hardware, real-key, or secret-material path. The SDK's mock and
development features are never forwarded through Core's production features.

### What the evidence proves—and what it does not

The harness provides compile-time and deterministic offline evidence for:

- explicit adapter-owned Core signing-tier requirements for SDK v2.0.17 rail
  `TrustTier` (`Strict`/`Managed`/`Expedient` require `T1`/`T2`/`T3` or
  stronger); SDK `T4` is observation-only and is not a sign-capable
  `ObserverOnly` mapping;
- serde round trips for both sides' trust types, SDK signing/attestation DTOs,
  and Core signing fixtures;
- `MempoolPolicy` configuration in a test-local evidence record; disabled or
  non-canonical Core policies and invalid SDK policy values fail closed;

The trust mapping is an adapter-owned policy check, not an SDK or Core enum
mutation. It does not make SDK `T4` production-eligible or authorize a signing
or settlement operation. Transaction parsing, classification, policy
enforcement, signing, and attestation remain owned by their respective
downstream layers.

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
| `lib-conxian-core-enclave` | Workspace member; no feature flags | Git tag `v2.0.17` | `1.98.1+` workspace floor | None; simulator/mock/dev paths are not enabled |
| Core SDK features | Optional direct SDK dependency | Git tag `v2.0.17` at `150804eb62489e5fa971349d95aab03640a2a156` | `1.98.1+` | None by default |

The companion adapter is intentionally narrower than the SDK. It supports
explicit algorithm conversion, a deny-by-default chain/algorithm allowlist,
deterministic derivation-path rendering, digest-only SHA-256 request
construction, conservative trust-tier gates, request-bound attestation evidence
retention, adapter-owned rail/network policy, typed Core envelope replay
binding, and typed public response mapping. Provider lifecycle, cryptographic
signature/attestation verification, replay storage/cache TTL, networking,
persistence, telemetry, and environment-specific policy remain outside Core and
this adapter. See
[`addons/lib-conxian-core-enclave/README.md`](../addons/lib-conxian-core-enclave/README.md)
and [`SIGNING_ARCHITECTURE.md`](SIGNING_ARCHITECTURE.md).
