# Specification 013: Linking and the executable

**Branch**: `013-linking-and-binary` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M0 · **Source**: security review of 11-12-2026 (D-054); design
document sections 4.1 (linking), 7.1 and 7.2, chapter 14 (binary size); decisions D-002, D-009, D-012.

## Summary

The last phase links the application's objects, the standard library, the runtime and the assets into one executable.
By default it is a static, position-independent ELF executable built against musl with rt's own linker
(`rt-link`, D-048), so it runs in a `FROM scratch` image with nothing installed. Building for the other architecture needs no extra
install, because the toolchain carries the musl sysroot and the prebuilt runtime for `linux-x64` and `linux-arm64`. With
`--libc gnu` the executable links glibc dynamically. This specification defines the inputs, the sections the executable
carries (assets, prerendered pages, route tables, `.rt_lines`, the build manifest), its entry point, and the output
layout of `dist/`.

## User stories

### Story 1: one file to deploy (P1)

As someone who deploys an rt application, I want `rt build` to give me one executable that runs on any Linux of its
architecture, so that I copy it and run it.

Independent test: build `examples/hello`, copy it into a `FROM scratch` image, run it, request `/`.

Acceptance scenarios:

1. Given `rt build --release`, when it finishes, then `dist/hello` exists, `readelf` shows neither an interpreter nor a needed
   library and the file runs in an empty image.
2. Given `rt build --release --target linux-arm64` on an x86_64 host, when it finishes, then the executable is an
   AArch64 ELF and runs under `qemu-aarch64`.

### Story 2: a glibc executable when needed (P2)

As someone who links a C library only available for glibc through FFI (060), I want a glibc build.

Acceptance scenarios:

1. Given `--libc gnu`, when built, then the executable needs `libc.so.6` and runs on Ubuntu 22.04 and later.

## Requirements

### Functional requirements

- **FR-001**: The linker is `rt-link`, with the relocations of `wild` (D-048, D-065), called in process by `rtc-link` with an explicit
  input list; no system linker or compiler driver is used for musl targets.
- **FR-002**: Inputs are the application objects (012 or 052), the prebuilt static libraries of the target
  (`librt_runtime.a`, which is `rt-start` with `rt-engine`, `rt-runtime`, `rt-gc`, `rt-abi`, and the `rt-std-*` crates the program uses),
  the compiled `std/` modules, the static libraries of FFI crates (060), `libunwind.a`, and the musl `rcrt1.o`, `crti.o`,
  `crtn.o`, `libc.a`.
- **FR-003**: Default output: static PIE (`-static -pie`), `--gc-sections`, `-z relro -z now`, a
  non-executable stack, the table of unwind information (`--eh-frame-hdr`), and a build id that hashes the inputs
  (`contracts/link-command.md`), so that the manifest can hold it; with `--libc gnu`: dynamic PIE against the system sysroot found by `rt doctor`.
- **FR-004**: The executable has these extra sections: `.rt_assets` (embedded assets, 045), `.rt_pages` (prerendered
  pages, 043), `.rt_routes` (route table, 033), `.rt_fn` (server function table, 044), `.rt_lines` (017), `.rt_types`
  (collector type info, 011), `.rt_locales` (data of the locales, 019) and `.rt_manifest` (`contracts/manifest.md`).
  `contracts/sections.md` has their layout and says who writes each one.
- **FR-005**: The entry point `_start` of the C runtime calls `main` of the startup object `rt-start` (D-066), which
  installs the engine allocator (002 FR-006); `rt-runtime` reads the configuration (054), registers the type tables,
  starts the cores and calls `rt_program_init` of the compiled program on each one.
- **FR-006**: `--target linux-x64|linux-arm64` selects the target; the toolchain ships the musl sysroot and prebuilt
  libraries of both (D-009); a target missing from the toolchain fails with `build::target-missing` and the
  `rt upgrade` line that installs it; so does a file of glibc that the system lacks, with the package that has it.
- **FR-007**: `dist/` layout: `dist/<name>` (the executable), `dist/<name>.assets/` (assets above the inline limit,
  D-012), `dist/<name>.debug` (separate DWARF when `--split-debuginfo`), `dist/<name>.cdx.json` (the SBOM of FR-011), and `dist/build.json` (the manifest as JSON).
- **FR-008**: `--strip` removes DWARF and symbols but keeps `.rt_lines`; `--split-debuginfo` moves DWARF to
  `dist/<name>.debug` with a `.gnu_debuglink`, and the symbols go with it. With both options it does what
  `--split-debuginfo` does.
- **FR-009**: Linking in development builds skips the link when no object changed and otherwise relinks
  in full with `rt-link`, reusing the cached objects of unchanged modules (018); `wild` does not link incrementally, so
  the speed comes from its full link. The link of `examples/modules-200` takes under 80 ms.
- **FR-010**: The build is reproducible: the same sources, lock file, toolchain and options produce the same bytes
  (`SOURCE_DATE_EPOCH` respected, no paths of the build machine in the output; paths are relative to the project root).
- **FR-011**: Every executable carries a software bill of materials in CycloneDX 1.6 JSON: the toolchain version, every rt package with its version, source and checksum, every user crate with its license, the crates of the runtime that the program links with the origin of the copied and imported ones, from `docs/origin.md`, and what it links from the Rust toolchain (the standard library of Rust, and with musl `libc.a` and `libunwind.a`); it is embedded in `.rt_manifest`, written to `dist/<name>.cdx.json`, and printed by `<app> --rt-sbom`.

### Success criteria

- **SC-001**: `examples/hello`, compiled for `linux-x64` and `linux-arm64`, runs in a `FROM scratch` image.
- **SC-002**: `examples/fullstack` release executable under 20 MB (chapter 14), measured and recorded.
- **SC-003**: Two builds on two machines give the same SHA-256.
- **SC-004**: Incremental link of `examples/modules-200` under 80 ms.
- **SC-005**: The SBOM of `examples/fullstack` validates against the CycloneDX 1.6 schema and lists every component of its lock file and of the linked runtime.

## Edge cases

- A symbol that no file defines, or a file the linker cannot read: `build::link`, one for each problem.
- An FFI crate that needs a system library not available as a static archive: with musl the build fails with
  `build::dynamic-lib` and suggests `--libc gnu`.
- Assets over 4 GiB total in `.rt_assets`: refused with `build::assets-too-large`; they go to `dist/<name>.assets/`.
