# Deploy and rollback runbook — lib-conxian-core

**Scope:** lib-conxian-core services listed in [`SERVICE_CATALOGUE.md`](SERVICE_CATALOGUE.md).
**Owner:** `conxian-labs-operations`. **Last reviewed:** 2026-12-13.

This is the routine deploy and rollback path. It is not a production-acceptance
record and not an incident policy; see `conxian-business/docs/ITIL_OPERATING_MODEL.md`.

---

## 1. Preconditions

- The change is merged through the repository's promotion route and every required
  check is green on the exact commit being deployed.
- The change record states type, service(s), risk, rollback and verification.
- Credentials come from the repository's approved secret store. Never paste a
  secret into a workflow, issue or chat.

## 2. Deploy

1. Dispatch `.github/workflows/crates-publish.yml` against the intended revision.
2. Watch the run to completion; do not start a second deploy while one is running.
3. Capture the run ID as the deploy evidence.

## 3. Verify

| Service | Probe |
|---|---|
| `lib-conxian-core` | n/a (library) |
| `enclave-feature` | n/a (library) |

- Confirm the deployed version matches the intended commit or tag.
- If a probe fails twice in a row, stop and roll back. Do not retry a failing
  deploy more than once without new information.

## 4. Rollback

1. Run `cargo yank --version <version>` for the affected release.
2. Publish a patch release through `release-standard.yml`.
3. Record the yank and the replacement version in the change record.

After rollback: re-run the probes, record the rollback run ID, and open a problem
record if the cause is not understood.

## 5. References

- Deploy workflow: `.github/workflows/crates-publish.yml`
- Related records and commands:
- `CONTRIBUTING.md`
- `CHANGELOG.md`

## 6. Post-deploy

- Attach the deploy and verification evidence to the change record.
- Record any residual risk with an owner and review date.
- An incident is declared only when a live service is degraded; a failed deploy
  that never served traffic is a change failure.
