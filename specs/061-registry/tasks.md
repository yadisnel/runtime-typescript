# Tasks: 061 Registry

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: tests first
- [ ] T001 [US1] `registry/tests/`: local registry in Docker and publish tests with valid and invalid packages; fail first (FR-002)
- [ ] T002 [US2] `registry/tests/`: IR download test from a project; fail first (FR-003)
- [ ] T003 [US3] `registry/tests/`: page tests at every width in light and dark; fail first (FR-007, SC-003)

## Phase 2: the registry
- [ ] T004 [US1] `registry/` and `crates/rt-cli/src/cmd/publish.rs`: `rt publish`, `rt yank`, `rt login`, `rt logout`, `GET /api/v1/packages/{scope}/{name}`, `GET /api/v1/packages/{scope}/{name}/{version}/archive`, `GET /api/v1/packages/{scope}/{name}/{version}/ir/{target}`, `PUT /api/v1/packages/{scope}/{name}/{version}`, `GET /api/v1/search`, `GET /api/v1/advisories`, `POST /api/v1/scopes`, `web pages` (FR-001, FR-002, FR-003, FR-005, FR-006, FR-009)
- [ ] T005 `registry/src/workers/`: isolated reference builds on both targets (FR-003)
- [ ] T006 `registry/src/workers/`: documentation generation per version (FR-004)
- [ ] T007 `registry/src/server/`: immutability and yanking (FR-005)
- [ ] T008 `registry/src/routes/`: advisory feed administration (FR-006)
- [ ] T009 the application built only with `rt:*` modules (FR-007)
- [ ] T010 `registry/README.md`: deployment documentation with the authorization rule (FR-008)
- [ ] T011 `crates/rt-cli/src/cmd/login.rs`: OAuth and magic-link login, scoped tokens (FR-009)

## Security review (D-054)

- [ ] T012 `registry/tests/`: provenance, signature and tamper tests on the local registry; fail first (FR-010, FR-011, SC-004)
- [ ] T013 the `provenance` attestation endpoint, registry signing, key publication at `/.well-known/rt-registry-keys` and rotation in `registry/src/server/attestations.server.ts` (FR-010)
- [ ] T014 signature verification and key ids in `rt.lock` in `crates/rt-pkg/src/verify.rs`, `rt audit --provenance`, `require_provenance` (FR-011)
- [ ] T015 mandatory two-factor authentication, scoped expiring tokens and `trusted publishing` from CI OIDC (FR-012)
## Phase 3: closing
- [ ] T016 `docs/tracking.md`: latency measurements (SC-002)
- [ ] T017 coverage of `registry/` at 95 % (SC-001)

