# Specification 058: Toolchain distribution

**Branch**: `058-toolchain-distribution` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M4 · **Source**: security review of 11-12-2026 (D-054); design document sections 7.1 and 7.2 and chapter 16 (M4 cross-compilation); decisions D-009, D-015, D-030, D-031.

## Summary

The toolchain reaches developers as one archive per host architecture with the `rt` binary, the linker, the musl
sysroots and the prebuilt runtime for both targets, so building for either architecture needs nothing else installed.
`install.sh` verifies a signed manifest before installing; `rt upgrade` switches versions and rolls back. Archives are
built reproducibly in the pinned Linux image and published as releases of the GitHub repository, each publication with
the owner's authorization. This specification also gives the container image recipe for deployments.

## User stories

### Story 1: install in one line, verified (P1)

As a developer, I want to install rt with one command and know the files are the published ones.

Independent test: install on clean Ubuntu 22.04, 24.04, Debian 12, Fedora 41 and Alpine 3.21 containers on both architectures; a tampered archive is refused.

Acceptance scenarios:

1. Given a manifest whose signature does not verify, when `install.sh` runs, then it stops with an error and installs nothing.

### Story 2: reproducible archives (P1)

As the owner, I want two builds of the same version to give the same bytes.

Independent test: build an archive twice in different containers and compare SHA-256.

### Story 3: upgrade and roll back (P2)

As a developer, I want to change versions safely.

Independent test: upgrade, check `rt --version`, roll back.

## Requirements

### Functional requirements

- **FR-001**: Every entry of `contracts/api-distribution.md` exists with its behaviour.
- **FR-002**: The archive contains everything needed to build for both targets with musl, and for glibc with the system sysroot (D-009). Its `rt` is built with the profile `toolchain`, and the runtime with `release` (D-079).
- **FR-003**: Archives are reproducible: fixed `SOURCE_DATE_EPOCH`, sorted entries, fixed ownership and permissions, pinned inputs.
- **FR-004**: The manifest lists every file with its SHA-256 and is signed with Ed25519; the public key is embedded in `install.sh` and in `rt` for `rt upgrade`; key rotation is supported by a list of keys with validity dates.
- **FR-005**: The release signing key lives in Vault and reaches `cargo xtask release` through a pipe; it is never written to disk or printed (common rules).
- **FR-006**: Publishing a release is an action with effects: `cargo xtask release` asks for confirmation and runs only with the owner's yes for that release.
- **FR-007**: `rt upgrade` verifies like `install.sh` and keeps the previous version for rollback.
- **FR-008**: Executables print the license notices of what they link with `--rt-licenses` (D-015).
- **FR-009**: Each toolchain release publishes its own CycloneDX SBOM (every workspace crate with its origin row, LLVM with its pinned source) and an in-toto provenance statement of the CI build, signed with the release key.

### Success criteria

- **SC-001**: Installation works on the five distributions and both architectures.
- **SC-002**: Two builds of the same version have identical archives.
- **SC-003**: Tampering with any byte of the archive or the manifest is detected.
- **SC-004**: The release SBOM lists every crate of the workspace and LLVM, and its provenance verifies against the release key.

## Edge cases

- No network: `install.sh` accepts a local archive and manifest with `--from <dir>`.
- A host with an older kernel than 5.15: `rt doctor` warns and the epoll fallback is used (D-004).
