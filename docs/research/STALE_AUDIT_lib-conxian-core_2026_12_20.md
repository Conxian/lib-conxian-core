# Stale-claim audit — lib-conxian-core (session 7 of 16)

> **Date:** 2026-12-20 | **Commit:** `d1f4b67` | **Method:** current-facing docs vs code
> **Scope:** README, AGENTS, SECURITY, `docs/API.md`, `docs/PRD.md`,
> `docs/COMPATIBILITY.md`, `docs/governance/*`, `docs/INTEGRATION_TESTING.md`,
> `docs/RELEASE_PROCESS.md`, `docs/PHASE1_ISSUES_ROADMAP.md`
> **Excluded by design:** `CHANGELOG`, `docs/SESSION_RESEARCH_LOG.md` (historical), `docs/archive`.

## Verdicts

| # | Claim | Source | Evidence | Verdict | Action |
|:--|:---|:---|:---|:---|:---|
| 1 | "v0.3.x supported; v0.2.x EOL" | SECURITY | `Cargo.toml` 0.4.1 | **Stale** | Fixed to v0.4.x / v0.3.x EOL |
| 2 | AGENTS title "v0.3.3" | AGENTS | 0.4.1 | **Stale** | Fixed to v0.4.1 |
| 3 | API reference "v0.3.3"; "Rust 1.98.1" | `docs/API.md` | 0.4.1; `rust-version` 1.100.0 | **Stale** | Fixed |
| 4 | PRD "v0.3.3" | `docs/PRD.md` | 0.4.1 | **Stale** | Fixed |
| 5 | Governance scorecards / CXIP / roadmap / integration / release examples "0.3.3" | `docs/governance/*`, `docs/INTEGRATION_TESTING.md`, `docs/RELEASE_PROCESS.md`, `docs/PHASE1_ISSUES_ROADMAP.md` | 0.4.1 | **Stale** | Fixed to 0.4.1 |
| 6 | "Core 0.3.3, Rust 1.98.1, root SDK v2.0.17" | `docs/COMPATIBILITY.md` | Core 0.4.1 / Rust 1.100.0 / root SDK 2.1.0 / companion 2.0.17 | **Stale** | Rewritten to current split |
| 7 | Root optional SDK `2.1.0` at rev `5b07d5d`; companion adapter `=2.0.17` | `Cargo.toml`, `addons/*/Cargo.toml` | Both pins real | Accurate | Distinguished in COMPATIBILITY |
| 8 | README badge/status 0.4.1 | README | 0.4.1 | Accurate | — |
| 9 | Enclave SDK `2.1.0` refs | README, AGENTS, API, INTEGRATION | Core pins 2.1.0 (latest SDK is 2.2.1) | Accurate for this repo | — |

## Fixed in this PR

- SECURITY: supported line → v0.4.x.
- AGENTS: title → v0.4.1.
- API/PRD/governance/integration/release/roadmap: Core version → 0.4.1; API MSRV → 1.100.0.
- `docs/COMPATIBILITY.md`: rewritten to Core 0.4.1 / Rust 1.100.0 / root SDK 2.1.0 /
  companion 2.0.17, with the harness section marked as a v2.0.17 historical baseline.

## Unverifiable without runtime

- Protocol/runtime qualification, independent cryptographic review, and downstream
  adoption.

## Next session

`conxian-business` (L4 BOS). Then the three sites, `.github`, `.github-private`,
`conxian-tenant0-access`, `dual-spiral-research-extension`, `governance-provider`.
