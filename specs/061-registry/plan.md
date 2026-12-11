# Implementation plan: 061 Registry

**Branch**: `061-registry` · **Date**: 11-12-2026 · **Specification**: [spec.md](./spec.md)

## Summary

An rt application with an API, pages and build workers.

## Technical context

- Languages: rt TypeScript (the registry), Rust (CLI commands).
- Storage: PostgreSQL and S3-compatible storage.

## Constitution check

| Principle | Result | Note |
| --- | --- | --- |
| I. Strict mode | Complies | Only packages that pass `rt check` |
| II. One core | Complies | An rt application |
| III. One compiler | Complies |  |
| IV. Linux | Complies | Reference builds on both targets |
| V. Batteries | Complies | Built with `rt:*` only |
| VI. Secure | Complies | Signed uploads, immutable versions, advisories |
| VII. Verification first | Complies |  |
| VIII. Performance | Complies | Budget below |
| IX. No third-party dependencies | Complies | Workspace crates only (D-046) |
| X. Nothing deferred | Complies |  |

## Structure

```text
registry/{rt.toml, src/routes/, src/server/, src/workers/, migrations/, tests/}
crates/rt-cli/src/cmd/{publish.rs, yank.rs, login.rs}
```

## Performance budget

SC-002.

## Complexity tracking

None.
