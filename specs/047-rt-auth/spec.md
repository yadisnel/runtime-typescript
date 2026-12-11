# Specification 047: `rt:auth`

**Branch**: `047-rt-auth` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M3 · **Source**: Next.js and Auth.js guidance on passkeys, magic links and authorization (review D-039); design document sections 6.5 and 9.2 (`sesion.leer`, `ctx.auth.require`) and the `rt:auth` row of 12.1.

## Summary

`rt:auth` covers authentication for web applications: sessions in sealed cookies or in Redis or SQL, an `auth`
middleware that loads the user and gives handlers `ctx.auth.require()`, password hashing with Argon2id, signed
cookies, JWT signing and verification with JWKS, OAuth 2.1 and OpenID Connect clients with PKCE for the common
providers and any OIDC issuer, and TOTP for second factors. Defaults are the safe ones: `__Host-` cookies with
`Secure`, `HttpOnly` and `SameSite=Lax`, no `alg: none`, session regeneration after login.

## User stories

### Story 1: login, session and protected actions (P1)

As a developer, I want users to log in with a password, keep a session and call actions that require it.

Independent test: the `fullstack` login flow: wrong password, right password, protected action with and without session.

Acceptance scenarios:

1. Given no session, when `darLike` runs `ctx.auth.require()`, then the answer is 401.
2. Given a successful login, then the session id is regenerated and the cookie has `__Host-`, `Secure`, `HttpOnly`, `SameSite=Lax`.

### Story 2: sign in with a provider (P2)

As a developer, I want sign-in with Google, GitHub, Microsoft, Apple or any OIDC issuer.

Independent test: an OIDC test provider in Docker (Keycloak) and recorded responses for the four named providers.

### Story 3: tokens for APIs (P2)

As a developer of an API, I want to verify JWTs from an identity provider with its JWKS.

Independent test: JWT test vectors from RFC 7515, RFC 7519 and RFC 8037; `alg` confusion attacks refused.

## Requirements

### Functional requirements

- **FR-001**: Every symbol of `contracts/api-rt-auth.md` exists with its behaviour.
- **FR-002**: Session cookies use the `__Host-` prefix and the safe attributes; cookie sessions are sealed with `aead.seal` (046); server-side sessions store data in Redis or SQL keyed by a random 32-byte id.
- **FR-003**: Passwords hash with Argon2id on the blocking pool; verification accepts bcrypt and scrypt hashes for migration and `needsRehash` reports them.
- **FR-004**: JWT verification refuses `alg: none`, mismatched algorithms and keys, expired and not-yet-valid tokens beyond the tolerance, and validates claims against their type.
- **FR-005**: OAuth and OIDC follow OAuth 2.1 with PKCE S256 and state in a sealed cookie; ID tokens are verified with the issuer's JWKS; discovery from `/.well-known/openid-configuration`.
- **FR-006**: `auth` middleware types `ctx.state.user` and `ctx.auth.require` (401 when absent).
- **FR-007**: TOTP follows RFC 6238 with a configurable window.
- **FR-008**: Passkeys follow WebAuthn Level 3: registration and authentication ceremonies with the `challenge` value sealed per session, ES256, EdDSA and RS256 credentials, `none` and `packed` attestation, user verification required by default, discoverable credentials for username-less sign-in, and conditional mediation (autofill).
- **FR-009**: Magic links send a one-time sign-in link by email (050) whose token is 32 random bytes stored as its SHA-256, valid 15 minutes, used once, bound to the browser that asked with a sealed cookie.
- **FR-010**: Authorization policies declare who may do what (`policy`, `can`, `authorize`) as typed functions over the user and the resource; `authorize` throws `HttpError` 403 (033), which 067
  renders with the `_forbidden.tsx` page, and is usable in loaders, routes, actions and middleware; `rt lint` reports server functions that read the session but call no `authorize` (`lint::unauthorized-action`).

### Success criteria

- **SC-001**: Every symbol has tests, with the RFC vectors and the OIDC test provider.
- **SC-002**: Session read from a sealed cookie under 2 µs.
- **SC-003**: The attack corpus (algorithm confusion, `none`, expired tokens, state mismatch, PKCE mismatch, session fixation) is refused 100 %.
- **SC-004**: The WebAuthn test vectors of the specification and a virtual authenticator in Chromium (CDP WebAuthn domain) pass registration and authentication.
- **SC-005**: A magic link works once, expires after 15 minutes and fails in another browser.

## Edge cases

- Two secrets during rotation: cookies sealed with the old one are read and re-sealed with the new one.
- A JWKS endpoint down: cached keys are used until `cacheTtl` × 2, then verification fails with `ERR_JWKS_UNAVAILABLE`.
