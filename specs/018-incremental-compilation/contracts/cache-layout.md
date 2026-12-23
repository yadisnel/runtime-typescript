# Contract: cache layout

```text
.rt/cache/
  v<cache-version>/
    build/<key>.bin         (the record of the last build with a manifest and its options, FR-010)
    parse/<key>.bin   check/<key>.bin   ir/<key>.bin   obj/<backend>/<target>/<key>.o
    link/<target>/<mode>/   (the objects of the last link, by their place in it)
    link.lock               (held by the build that links)
~/.cache/rt/
  std/v<cache-version>/obj/...        (the objects of the modules of the standard library)
  scripts/v<cache-version>/...        (the cache of the scripts without a project, 040 FR-009)
  scripts/run/<id>/                   (the executable of each one)
  deps/<name>@<version>/<target>/...
```

Each entry ends with a 32-byte BLAKE3 of its content, checked on read. It is written in a file `.writing-*` of the same
folder and renamed. An entry of `build/` is written again by each build of its key; the others never change. There is no
index: the last use of an entry is the modification time of its file, which a read sets.
The key never depends on a time.
