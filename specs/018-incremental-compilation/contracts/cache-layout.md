# Contract: cache layout

```text
.rt/cache/
  v<cache-version>/
    parse/<key>.bin   check/<key>.bin   ir/<key>.bin   obj/<backend>/<target>/<key>.o
    link/<target>/<mode>/   (the objects of the last link, by their place in it)
    link.lock               (held by the build that links)
~/.cache/rt/
  std/<toolchain>/...   deps/<name>@<version>/<target>/...
```

Each entry ends with a 32-byte BLAKE3 of its content, checked on read. It is written in a file `.writing-*` of the same
folder and renamed. There is no index: the last use of an entry is the modification time of its file, which a read sets.
The key never depends on a time.
