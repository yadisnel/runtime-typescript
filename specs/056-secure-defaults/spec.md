# Specification 056: Secure defaults

**Branch**: `056-secure-defaults` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M4 · **Source**: security review of 11-12-2026 (D-054); design document sections 2.1 and 13.3, principle VI; decisions D-035.

## Summary

This specification gathers the protections an rt application has without writing code, and checks them together:
escaping of every JSX interpolation (042), SQL only from parameterized templates (036), input validated from types on
routes and server functions (033, 044, 048), CSRF on actions (044), safe cookie attributes (033, 047), the standard
security headers with a nonce-based Content Security Policy, request size and time limits (D-035), no code evaluation and
no install scripts (003, 059), TLS with modern settings (032). It defines the security test corpus that every release
must pass and the startup warnings when a protection is turned off.

## User stories

### Story 1: protected without trying (P1)

As a developer who knows little about web security, I want a new project to resist the common attacks.

Independent test: the attack corpus of `e2e/security/` against a project created by `rt new --template fullstack` with no changes.

Acceptance scenarios:

1. Given a stored XSS payload in a user name, when rendered, then the page shows it as text.
2. Given a cross-site form post without the CSRF token, then 403.

### Story 2: visible when weakened (P2)

As a reviewer, I want every disabled protection listed.

Independent test: disable CSP and CSRF on one action; startup logs and `rt check --security` list both.

## Requirements

### Functional requirements

- **FR-001**: Every entry of `contracts/api-security.md` exists with its behaviour.
- **FR-002**: The attack corpus covers OWASP Top 10 2021 categories applicable to the framework: XSS in every HTML context, SQL injection, CSRF, open redirects (`ctx.redirect` refuses absolute URLs to other hosts unless allowed), path traversal in static files, header injection (CR and LF refused in header values), request smuggling (conflicting `Content-Length` and `Transfer-Encoding` refused), oversized bodies, slow clients, cookie theft (`HttpOnly`), clickjacking (`X-Frame-Options` and `frame-ancestors`).
- **FR-003**: The default Content Security Policy is `default-src 'self'; script-src 'self' 'nonce-<per-request>'; style-src 'self' 'nonce-<per-request>'; img-src 'self' data:; object-src 'none'; base-uri 'self'; frame-ancestors 'self'`, with the nonce added by the renderer to rt's own scripts and styles. Pages prerendered at build time (043, 066)
  cannot carry a per-request nonce, so their policy lists the SHA-256 hashes of their inline scripts and styles,
  computed when they are rendered.
- **FR-004**: Each disabled protection produces one warning line at startup and appears in `rt check --security`.
- **FR-005**: Release executables refuse `insecureSkipVerify` TLS unless `RT_ALLOW_INSECURE_TLS=1` (032).
- **FR-006**: Dependencies have no install scripts, and `rt audit` reports advisories for locked versions (059).
- **FR-007**: The threat model `docs/security/threat-model.md` lists, per component (compiler and `comptime`, runtime and collector, HTTP stack, TLS and crypto, standard library clients, registry and packages, toolchain distribution), its assets, trust boundaries, STRIDE threats and the requirement that mitigates each; a requirement change that affects a boundary updates it in the same change.
- **FR-008**: The repository has `SECURITY.md`: reports through GitHub private vulnerability reporting of `yadisnel/runtime-typescript`, acknowledgement within 3 working days, a fix or mitigation within 90 days, coordinated disclosure, and the list of supported versions; advisories are published as GitHub security advisories and in the registry's advisory feed so `rt audit` sees them.
- **FR-009**: Every match on the backtracking engine `rt-regex` (every `RegExp` of 019 and the `rt:text` patterns that 025 cannot compile to a DFA) runs with a step limit and throws `RangeError` `ERR_REGEX_STEPS` past it; the limit of a match is `regex.max_steps` steps, 1,000,000 by default, and 16 more for each unit of the text from where the search starts, and a step is a backtrack, or 64 units of the text that a loop or a backreference reads; `rt lint` reports patterns with nested or overlapping quantifiers as `lint::regex-redos`.
- **FR-010**: Native code is visible and can be forbidden: `rt check --security` and `rt audit` list every crate and C library the program links with its `unsafe` usage count, and `[security] native = "deny" | "allow-list"` refuses native dependencies or allows only listed ones.
- **FR-011**: Before the first release to third parties, an independent external audit covers `rt-tls`, `rt-crypto`, `rt-x509`, the HTTP/1.1 and HTTP/2 implementations, the parsers of untrusted input, the arena and collector, and `comptime` confinement; every finding is fixed or answered in its report under `docs/audits/`, and the release waits for it.
- **FR-012**: Files served from `rt:storage` and user uploads default to `X-Content-Type-Options: nosniff`, `Content-Disposition: attachment` unless the content type is in `[storage] inline_types` (images by default), and a sandboxing `Content-Security-Policy` (`sandbox; default-src 'none'`).

### Success criteria

- **SC-001**: The attack corpus passes 100 % on a default `fullstack` project.
- **SC-002**: Every protection has a test that it is on by default and a test of the warning when it is off.
- **SC-003**: The Mozilla Observatory scan of the `fullstack` example served over TLS scores A+.
- **SC-004**: The threat model covers every component listed, each threat with a requirement id; `SECURITY.md` exists and the advisory flow is tested end to end with a test advisory.
- **SC-005**: The ReDoS corpus (classic exponential patterns) ends each match within the step limit, and every pattern of the corpus is flagged by the lint rule.
- **SC-006**: With `native = "deny"`, a project that adds a crate fails `rt check` with `ffi::native-denied`.

## Edge cases

- A developer who needs inline scripts: `unsafeHTML` with a nonce from `ctx.cspNonce`, flagged by `rt lint`.
- An embed of the app in an iframe on another site: `[security] frame = ["https://partner.example"]` sets `frame-ancestors`.
