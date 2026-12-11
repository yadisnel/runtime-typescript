# Contract: the link inputs for musl targets

```text
rt-link -static-pie --no-dynamic-linker -z relro -z now -z noexecstack --gc-sections --build-id=sha1
  -o dist/<name> <sysroot>/lib/rcrt1.o <sysroot>/lib/crti.o
  <app objects> <std objects> <rt-std libraries> <ffi libraries> librt_runtime.a libunwind.a
  <sysroot>/lib/libc.a <sysroot>/lib/crtn.o
```

Identical code folding is not used: `wild` does not list it among its features, and the merging of identical
instantiations of 008 FR-007 removes the duplicates that generic code produces.
