# Contract: cache layout

```text
.rt/cache/
  v<cache-version>/
    parse/<key>.bin   check/<key>.bin   ir/<key>.bin   obj/<backend>/<target>/<key>.o
    link/<target>/<mode>/   (incremental link state)
    index.db          (key → size, last use; plain append-only log)
~/.cache/rt/
  std/<toolchain>/...   deps/<name>@<version>/<target>/...
```

Each entry ends with a 32-byte BLAKE3 of its content, checked on read.
