# Tasks: 047 `rt:auth`

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: copied and imported code (D-046)

- [ ] T001 TOTP, JWT and OIDC logic taken from `viuzi-otp`, `viuzi-jwt` and `viuzi-oidc` without `reqwest` or `tokio`, over `rt-crypto` and the HTTP client of 034 (FR-004, FR-005, FR-007)

## Phase 2: tests first
- [ ] T002 [US1] login flow tests on `examples/fullstack`; fail first (FR-002, FR-006)
- [ ] T003 [US2] `std/auth/tests/`: OIDC test provider in Docker and recorded provider responses; fail first (FR-005)
- [ ] T004 [US3] `std/auth/tests/`: JWT vectors and the attack corpus; fail first (FR-004, SC-003)

## Phase 3: the module
- [ ] T005 [US1] `std/auth/`: `session`, `SessionManager.prototype.read`, `SessionManager.prototype.write`, `SessionManager.prototype.destroy`, `SessionManager.prototype.regenerate`, `SessionManager.prototype.middleware`, `auth`, `password.hash`, `password.verify`, `password.needsRehash`, `signedCookie.sign`, `signedCookie.unsign`, `jwt.sign`, `jwt.verify` (FR-001, FR-002, FR-003, FR-004, FR-006)
- [ ] T006 [US1] `std/auth/`: `jwt.decode`, `jwks.remote`, `oauth.client`, `OAuthClient.prototype.authorize`, `OAuthClient.prototype.callback`, `OAuthClient.prototype.refresh`, `totp.generate`, `totp.verify`, `totp.uri` (FR-001, FR-004, FR-005, FR-007)
- [ ] T007 `std/auth/password.ts`: password hashing on the blocking pool and legacy hash verification (FR-003)
- [ ] T008 `std/auth/signed.ts`: secret rotation for sessions and signed cookies (FR-002)

## Additions from the modern-frameworks review (D-039)

- [ ] T009 [US1] `std/auth/tests/`: WebAuthn vectors and Chromium virtual authenticator tests; fail first (FR-008, SC-004)
- [ ] T010 `std/auth/passkey.ts`: `passkey.registrationOptions`, `passkey.verifyRegistration`, `passkey.authenticationOptions`, `passkey.verifyAuthentication`, `passkey.client` over `rt-crypto` (FR-008)
- [ ] T011 magic link tests then `std/auth/magic.ts`: `magicLink.send`, `magicLink.verify` (FR-009, SC-005)
- [ ] T012 M5, once 063 exists: `std/auth/policy.ts`: `policy`, `can`, `authorize` and the `lint::unauthorized-action` rule of 063 (FR-010)
## Phase 4: closing
- [ ] T013 `docs/tracking.md`: session read benchmark (SC-002)
- [ ] T014 `docs/tracking.md`: coverage at 95 % (SC-001)

