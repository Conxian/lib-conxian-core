# lib-conxian-core

[![Rust CI](https://github.com/Conxian/lib-conxian-core/actions/workflows/main.yml/badge.svg)](https://github.com/Conxian/lib-conxian-core/actions/workflows/main.yml)
[![Version](https://img.shields.io/badge/version-0.3.3-blue.svg)](CHANGELOG.md)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache%202.0-blue.svg)](LICENSE)

Shared protocol primitives for the Conxian ecosystem.

Core is the shared public protocol/type boundary for `conxian.org`. Managed infrastructure and SLAs on `conxian-labs.com` consume it without adding custody or provider IO here. Bitcoin L1 is the canonical trust root for universal-chain service; Conxian issues no native token. See [architecture](ARCHITECTURE.md) and the [capability contract](docs/CAPABILITY_CONTRACT.md) before interpreting inventories as live support.

## ⚠️ Vault SDK Migration

For **hardware-backed signing, attestation, and policy primitives**, use
[`conxius-enclave-sdk`](https://crates.io/crates/conxius-enclave-sdk) (v2.1.0).
The SDK owns those boundaries, but provider production support requires
separate qualification; API presence and simulators are not hardware evidence.

For the fail-closed Core-to-SDK contract boundary, use the workspace companion
crate [`lib-conxian-core-enclave`](addons/lib-conxian-core-enclave/). It targets
the exact published SDK `=2.0.17`, keeps Core's default features SDK-independent,
and does not enable simulator/mock/dev bypass features by default.

> **v0.2.11 Breaking Change**: Deprecated modules (VaultSDK, Musig2, BitVM2, Wallet) have been removed.
> See [docs/MIGRATION.md](docs/MIGRATION.md) for migration instructions.

This repository provides shared protocol primitives used across the Conxian stack.

## Purpose

Provide reusable protocol-support primitives for Bitcoin-native and Conxian-aligned applications:

- Protocol primitives (types, state machines, invariants)
- Chain adapters (Bitcoin, Stacks, Lightning, RGB, Babylon, Fedimint)
- Control models (trust tiers per CON-791)

## Core Capabilities

- **Control Models:** Trust tier taxonomy (CON-791), lifecycle states, invariant validation
- **Chain Adapters:** Universal adapter trait for Bitcoin, Stacks, Lightning, RGB, Babylon, Fedimint
- **Anchoring:** State root persistence models
- **Deployment:** Deployment manifests and verification types
- **Risk profiles:** Versioned static chain-family metadata and fail-closed invariants

## Status

**v0.3.3 Stable.** This repository is the foundational platform core. Runtime implementation for the Unified API and protocol routing belongs in the standalone [`conxian-gateway`](https://github.com/Conxian/conxian-gateway).

## Repository Categorization & Support Tier

- **Categorization:** Primary Strategic Platform Core (Tier 1).
- **Target Audience:** Core protocol developers, security auditors, and system integrators building on the Conxian ecosystem.
- **Support Expectations:** Community best-effort with no guaranteed SLA. Non-binding targets are 5 business days for non-security triage, and 3 business days for security acknowledgement with 10 business days for triage. See [SUPPORT.md](SUPPORT.md) and [SECURITY.md](SECURITY.md).
- **Ownership & Release Guidance:** Governed by strict CODEOWNERS policies and fail-closed automated release pipelines. See [docs/governance/REPO_OWNERSHIP.md](docs/governance/REPO_OWNERSHIP.md) and [docs/RELEASE_PROCESS.md](docs/RELEASE_PROCESS.md).

## Scope

This repository owns shared primitives and reusable foundations. It adheres to strict architectural boundaries (CON-700) and does not contain environment-specific side effects or network IO.

## Relationship to Other Crates

| Crate | Purpose |
|-------|---------|
| [`conxius-enclave-sdk`](https://crates.io/crates/conxius-enclave-sdk) | Vault/security SDK boundary - hardware provider support remains evidence-gated |
| [`lib-conxian-core-enclave`](addons/lib-conxian-core-enclave/) | Fail-closed Core/SDK adapter - exact algorithm, digest, derivation, trust-policy, response, and BIP-110 preflight boundary |
| `lib-conxian-core` | Shared protocol primitives - control models, anchoring, chain types |
| [`conxian-gateway`](https://github.com/Conxian/conxian-gateway) | Runtime orchestration and middleware |

## Rust and feature compatibility

This crate supports Rust `1.100.0+` for both the default feature set and the
optional SDK features. The root optional dependency pins the reviewed `v2.1.0` revision
(also published to crates.io with matching `version = "2.1.0"`). See the
[compatibility matrix](docs/COMPATIBILITY.md) for the default graph, CI
coverage, and SDK release-coordination requirements.

## Usage

Add `lib-conxian-core` to your `Cargo.toml`:

```toml
[dependencies]
lib-conxian-core = "0.3.3"
```

Or use a table declaration when selecting dependency features:

```toml
[dependencies]
lib-conxian-core = { version = "0.3.3", default-features = false }
```

For the exact published SDK contract boundary, add:

```toml
[dependencies]
lib-conxian-core-enclave = "0.1.0"
conxius-enclave-sdk = "=2.0.17"
```

The root package's optional `enclave` feature remains available for direct
dependency compatibility, but the companion crate is the documented adapter
surface. See [docs/SIGNING_ARCHITECTURE.md](docs/SIGNING_ARCHITECTURE.md) and
[docs/COMPATIBILITY.md](docs/COMPATIBILITY.md) for supported capabilities and
the Rust `1.100.0+` effective toolchain floor.

### Quick Start

```rust
use lib_conxian_core::{
    control_model::{TrustTier, VerificationClass},
    ContractBridge,
};
use k256::ecdsa::SigningKey;

// Trust tier validation
assert!(TrustTier::Strict.is_production_allowed());

// Create signed contract call
let signing_key = SigningKey::from_slice(&private_key_bytes)?;
let signed_call = ContractBridge::create_signed_call(
    &signing_key,
    "ST1...contract-name.function-name",
    "function-name",
    vec![],
)?;
```

## Documentation

- **Migration Guide:** [docs/MIGRATION.md](docs/MIGRATION.md)
- **PRD:** [docs/PRD.md](docs/PRD.md)
- **API Reference:** [docs/API.md](docs/API.md)
- **Boundaries:** [docs/ARCHITECTURE_BOUNDARIES.md](docs/ARCHITECTURE_BOUNDARIES.md)
- **Signing Guides:** [docs/signing/README.md](docs/signing/README.md)
- **Compatibility Matrix:** [docs/COMPATIBILITY.md](docs/COMPATIBILITY.md)
- **Release Process:** [docs/RELEASE_PROCESS.md](docs/RELEASE_PROCESS.md)
- **Repo Ownership:** [docs/governance/REPO_OWNERSHIP.md](docs/governance/REPO_OWNERSHIP.md)
- **CXIP Index:** [docs/governance/CXIP_INDEX.md](docs/governance/CXIP_INDEX.md)
- **Alignment:** [docs/ALIGNMENT.md](docs/ALIGNMENT.md)

## Development

For full build, test, and verification procedures, see [CONTRIBUTING.md](CONTRIBUTING.md).

```bash
# 1. Rust compilation and tests
cargo build
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings

# 2. Architectural boundary and repository hygiene checks
python3 scripts/verify_contamination_guard.py
python3 scripts/verify_tracked_artifacts.py
python3 -m unittest discover -s scripts/tests -p 'test_*.py'
```

## Contact

- **Conxian Labs:** https://www.conxian-labs.com
- **Support:** support@conxian-labs.com
- **Security:** security@conxian.org (Primary), security@conxian-labs.com (Secondary)

## Governance & Security

This repository follows standardized governance and security defaults.

- **Contributing:** [CONTRIBUTING.md](CONTRIBUTING.md)
- **Security Policy:** [SECURITY.md](SECURITY.md)
- **Support:** [SUPPORT.md](SUPPORT.md)
- **Code of Conduct:** [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md)
- **Changelog:** [CHANGELOG.md](CHANGELOG.md)

## License

Dual-licensed under MIT and Apache 2.0. See [LICENSE](./LICENSE) for details.
