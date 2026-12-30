# Contract: cache layout

```text
.rt/cache/
  v<cache-version>/
    build/<key>.bin         (the record of the last build with a manifest and its options)
    parse/<key>.bin   check/<key>.bin   ir/<key>.bin   obj/<backend>/<target>/<key>.o
    comptime/<key>.bin      (the results of the calls of `comptime` of a package)
    asset/<key>.bin         (an image that a build made)
    link/<target>/<mode>/   (the objects of the last link, by their place in it)
    link.lock               (held by the build that links)
~/.cache/rt/
  std/v<cache-version>/obj/...        (the objects of the modules of the standard library)
  scripts/v<cache-version>/...        (the cache of the scripts without a project)
  scripts/run/<id>/                   (the executable of each one)
  deps/<name>@<version>/v<cache-version>/obj/...   (those of a version of a package)
  deps/<name>@<version>/asked/<hash>               (this rt asked the registry for them, for a target)
```

Each entry ends with a 32-byte BLAKE3 of its content, checked on read. It is written in a file `.writing-*` of the same
folder and renamed. An entry of `build/` is written again by each build of its key; the others never change. There is no
index: the last use of an entry is the modification time of its file, which a read sets.
The key never depends on a time.

A development build asks the registry of each package for its compiled code (`/ir/{target}`), once for each version of
rt and target, and not with `--offline`. It takes the entries that are whole and that it does not have. The signature of
the registry covers the checksum of the source, so code of another source is refused: the build says so in a warning and
compiles the package, as it does when the registry has no code or does not answer. An entry serves a program when its
module compiles to the same as in the reference build. A release build asks for nothing, as it compiles the program as
one.
