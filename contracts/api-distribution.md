# Contract: distribution

Installer, upgrade command, archive layout and build commands.

## A release

A release of the version `<v>` is the GitHub release `v<v>` of `yadisnel/runtime-typescript`, with these files:

| File | What it is |
| --- | --- |
| `rt-<v>-linux-x64.tar.zst`, `rt-<v>-linux-arm64.tar.zst` | The toolchain for each host |
| `manifest.json` | The version, the day of its commit, the name of the key, and for each archive its size, its SHA-256 and the SHA-256 of every file in it |
| `manifest.json.sig` | The 64 bytes of the Ed25519 signature of `manifest.json` |
| `install.sh` | The installer, with the public keys |
| `rt-<v>.cdx.json`, `rt-<v>.intoto.jsonl` | The bill of materials and the statement of provenance |

A version with a part after a hyphen, `0.3.0-nightly.1`, is a prerelease. Its manifest and its signature are also in the
release `nightly`, which is how the channel says its last version. The archives are always read from the release of their
version.

The public keys are the lines `<name> <key in hexadecimal> <first day> <last day>` of `crates/rt-pkg/release-keys.txt`, which
go into `rt` and into `install.sh`. A manifest is good when a key of the list with the name it says signed it and its day
is one of the days of the key. A new key is added to the list before the last day of the old one.

### `install.sh`

```ts
curl -fsSL https://github.com/yadisnel/runtime-typescript/releases/latest/download/install.sh | sh
```

Detects the architecture, downloads `manifest.json`, its signature and `rt-<version>-linux-<arch>.tar.zst`, verifies the
signature with the keys embedded in the script and the SHA-256 of the archive, installs to `~/.rt/<version>/` and links
`~/.rt/bin/rt`; prints how to add it to `PATH`. It needs `openssl` 3, `zstd`, `tar`, `sha256sum` and one of `curl` and `wget`,
and says which one is missing.

| Option | Effect |
| --- | --- |
| `--version <v>` | That version, in place of the last one |
| `--channel stable\|nightly` | The last version of a channel; `stable` without the option |
| `--from <dir>` | The files of a release in a folder, without a network |
| `--verify-provenance` | Also checks the bill of materials and the signature of the statement of provenance, and that the statement names the archive |

### `rt upgrade`

```ts
rt upgrade [--version <v>] [--channel stable|nightly]
```

Downloads, verifies and switches to another version; keeps the previous one for `rt upgrade --rollback`. A version that is
installed is used without a network. A channel does not install a version older than the one in use: `--version` does. It ends
with 1 when the release is not there or is not to be trusted, and with 3 when the network or the disk fails; the version in use
stays the same. An `rt` that `install.sh` did not install is not changed. `RT_RELEASES` has the address of a copy of the
releases, whose files are verified with the same keys.

### `rt upgrade --rollback`

```ts
rt upgrade --rollback
```

Switches back to the version that was in use before.

### `rt upgrade --reinstall`

```ts
rt upgrade --reinstall
```

Downloads the version in use again, verifies it and puts its files in the place of the ones that are there. It is for an
installation that has lost files or has changed ones, which `rt doctor` finds. The old files stay until the new ones are
whole.

### `toolchain archive`

```ts
rt-<version>-linux-<arch>.tar.zst: LICENSE, bin/{rt,llvm-profdata}, lib/rt/<target>-<libc>/{librt_runtime.a,librt_runtime.bc,librt_profile.a}, sysroot/musl-<target>/lib/, std/, crates/, debug/, licenses/
```

The layout of an installed toolchain. `bin/rt` is a static executable, so it runs on every distribution.
`librt_runtime.a` has the runtime and the crates of the library for the development builds, and `librt_runtime.bc` has
them as bitcode for the release builds: both with the names of their functions and without the lines of their code.
`librt_profile.a` writes the profile of a program, which `bin/llvm-profdata` reads. `sysroot/` has the objects and
libraries of musl that the pinned Rust toolchain brings. `crates/` has the crates that a Rust crate of a project uses. `licenses/` has the license and the notices of each copied
crate and of what the Rust toolchain links.

### `cargo xtask toolchain`

```ts
cargo xtask toolchain --version <v> --host linux-x64|linux-arm64
```

Builds a toolchain archive in the pinned Linux image, and its unsigned `manifest.json`, in `dist/toolchain/<host>/`. The version
is the one of the workspace. Two builds of a commit give the same bytes: the entries go in order, without owner or time, and the
paths of the machine are not in the executables. The LLVM that `rt` has inside is in the folder of `RT_LLVM_DIR`, or in
`target/llvm/<host>` when nobody says another. The first build makes it there from its pinned sources.

### `cargo xtask release`

```ts
cargo xtask release --version <v>
```

Builds the archives of the two hosts from a commit without changes, joins and signs the manifest with the key read from Vault
through a pipe, and creates the GitHub release after a person at a terminal types the version. `RT_RELEASE_KEY` has the path
of the key in Vault. It is a publishing action that needs the owner's yes each time: its tag starts the workflow `ci`.

### `cargo xtask release-key`

```ts
cargo xtask release-key <name> <first day> <last day>
```

Makes a key, writes its seed to `RT_RELEASE_KEY` in Vault unless there is one, and prints the line of
`crates/rt-pkg/release-keys.txt`.

### `Dockerfile examples`

```ts
FROM scratch
COPY dist/app /app
ENTRYPOINT ["/app"]
```

The image recipe that `rt new` writes as `Dockerfile`, with the name of the project. Its comments have the command that runs it
with a user that is not root.

### `release SBOM`

```ts
rt-<version>.cdx.json and rt-<version>.intoto.jsonl
```

A CycloneDX 1.6 document with every crate of the workspace, its license and the commit it was copied from, and LLVM with its
pinned source once a crate links it. An in-toto statement with a SLSA v1 predicate in a DSSE envelope signed with the key
of the release. `install.sh` verifies both when `--verify-provenance` is given.
