# Contract: build manifest

Embedded as JSON in `.rt_manifest` (`sections.md`) and written to `dist/build.json`; printed by `<app> --rt-info`.

| Field | Meaning |
| --- | --- |
| `name`, `version` | From `rt.toml` |
| `rt` | Toolchain version |
| `abi` | ABI version (010) |
| `target` | `linux-x64` or `linux-arm64` |
| `libc` | `musl` or `gnu` |
| `mode` | `development` or `release` |
| `backend` | `cranelift` or `llvm` |
| `build_id` | Hex build id of the ELF note |
| `source_date` | `SOURCE_DATE_EPOCH` used |
| `lock_hash` | BLAKE3 of `rt.lock` |
| `features` | Enabled build features |
| `functions` | Server function hashes (044) |

### `<app> --rt-sbom`

```ts
<app> --rt-sbom
```

Prints the embedded CycloneDX SBOM.

`--rt-info`, `--rt-sbom` and `--rt-licenses` (054) count only as the first argument, print the text and end with 0 without
starting any core. The exit code is 70 when `.rt_manifest` is damaged and 74 when the text cannot be written.
