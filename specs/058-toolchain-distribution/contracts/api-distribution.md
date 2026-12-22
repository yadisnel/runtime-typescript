# Contract: distribution

Installer, upgrade command, archive layout and build commands.

### `install.sh`

```ts
curl -fsSL https://github.com/yadisnel/runtime-typescript/releases/latest/download/install.sh | sh
```

Detects the architecture, downloads `rt-<version>-linux-<arch>.tar.zst` and `manifest.json` from the release, verifies the Ed25519 signature of the manifest with the key embedded in the script and the SHA-256 of the archive, installs to `~/.rt/<version>/` and links `~/.rt/bin/rt`; prints how to add it to `PATH`.

### `rt upgrade`

```ts
rt upgrade [--version <v>] [--channel stable|nightly]
```

Downloads, verifies and switches to another version; keeps the previous one for `rt upgrade --rollback`.

### `rt upgrade --rollback`

```ts
rt upgrade --rollback
```

Switches back to the previous version.

### `toolchain archive`

```ts
rt-<version>-linux-<arch>.tar.zst: bin/rt (with LLVM linked in, D-052), lib/rt/<target>-<libc>/{librt_runtime.a, librt_runtime.bc, librt_std_*.a, std/*.o}, sysroot/musl-<target>/lib/ (from the Rust toolchain's self-contained objects), std/, debug/
```

The layout of an installed toolchain (D-030).

### `cargo xtask toolchain`

```ts
cargo xtask toolchain --version <v> --host linux-x64|linux-arm64
```

Builds a toolchain archive reproducibly in the pinned Linux image: `rt` for the host, the runtime libraries and bitcode for both targets with musl and glibc, LLVM built by `scripts/build-llvm.sh`, the musl sysroots from pinned sources, `ld.lld`, the standard library sources and the debug scripts; writes `manifest.json` with SHA-256 of every file.

### `cargo xtask release`

```ts
cargo xtask release --version <v>
```

Builds both host archives, signs the manifest with the release key read from Vault through a pipe, and creates the GitHub release of `yadisnel/runtime-typescript` with the assets; it is a publishing action that needs the owner's yes each time.

### `Dockerfile examples`

```ts
FROM scratch
COPY dist/app /app
ENTRYPOINT ["/app"]
```

The image recipe `rt new` writes as `Dockerfile`, with a non-root user through `--user` in the run command documentation.

### `release SBOM`

```ts
rt-<version>.cdx.json and rt-<version>.intoto.jsonl
```

Published with each release and verified by `install.sh` when `--verify-provenance` is given.
