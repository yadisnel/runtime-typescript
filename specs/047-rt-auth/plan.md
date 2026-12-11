# Implementation plan: 047 `rt:auth`

**Branch**: `047-rt-auth` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

TypeScript module over `rt:crypto`, `rt:http` and `rt:validate`.

## Technical context

- Language: rt TypeScript.
- Testing: Keycloak in Docker as the OIDC provider.

## Constitution check

| Principle | Result | Note |
| --- | --- | --- |
| I. Strict mode | Complies | Every symbol has a static type |
| II. One core | Complies | State per core; nothing shared mutable |
| III. One compiler | Complies | Tests run in development and release builds |
| IV. Linux | Complies | Both targets |
| V. Batteries | Complies | Module of the standard library |
| VI. Secure | Complies | Inputs validated; errors with stable codes |
| VII. Verification first | Complies | Tests of each symbol before it |
| VIII. Performance | Complies | Budget below |
| IX. No third-party dependencies | Complies | Workspace crates only (D-046) |
| X. Nothing deferred | Complies |  |

## Structure

```text
std/auth/{mod.ts, session.ts, middleware.ts, password.ts, signed.ts, jwt.ts, jwks.ts, oauth.ts, totp.ts, tests/}
```

## Performance budget

SC-002.

## Complexity tracking

None.
