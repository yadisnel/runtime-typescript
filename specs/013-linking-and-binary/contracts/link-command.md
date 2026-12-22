# Contract: the link inputs

The options of a musl build and of a build with `--libc gnu`:

```text
rt-link -static -pie --no-dynamic-linker -z relro -z now -z noexecstack --gc-sections --eh-frame-hdr --no-undefined
  --build-id=0x<build id> -o dist/<name> <inputs>
```

```text
rt-link -pie --dynamic-linker <loader> -z relro -z now -z noexecstack --gc-sections --eh-frame-hdr --no-undefined
  --build-id=0x<build id> -o dist/<name> <inputs>
```

`--eh-frame-hdr` writes the table with which `libunwind` finds the unwind information of a static executable.

The build id is the first 20 bytes of a BLAKE3 hash of the options, of the bytes of each input in order and of the
contents of the sections rt adds. It is known before the link, so the manifest inside the executable can hold it, and it
does not depend on where the files are.

## Inputs with musl

```text
<sysroot>/lib/rcrt1.o <sysroot>/lib/crti.o
<app objects> <std objects> <sections object> <rt-std libraries> <ffi libraries>
librt_runtime.a <sysroot>/lib/libunwind.a <sysroot>/lib/libc.a <sysroot>/lib/crtn.o
```

`<sysroot>` is `sysroot/musl-<target>` of the toolchain. The libraries of rt and the std objects are in
`lib/rt/<target>-<libc>/`.

## Inputs with glibc

```text
Scrt1.o crti.o <app objects> <std objects> <sections object> <rt-std libraries> <ffi libraries>
librt_runtime.a libgcc_s.so.1 libm.so.6 libc.so.6 libc_nonshared.a <loader> crtn.o
```

The files of glibc come from the system: `usr/lib/<architecture>-linux-gnu`, `usr/lib64` or `usr/lib`, the first that has
`Scrt1.o`. The shared libraries are named directly, without the linker script `libc.so`.

Identical code folding is not used: `wild` does not list it among its features, and the merging of identical
instantiations of 008 FR-007 removes the duplicates that generic code produces.
