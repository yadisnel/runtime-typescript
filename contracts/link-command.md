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

The command line is what `rt build --verbose` prints: the linker is a library that `rtc-link` calls, and these options are
the ones it always applies. A shared library is recorded as needed only when the program uses one of its symbols, and a
symbol that an archive and a shared library have comes from the first of the two inputs.

`--eh-frame-hdr` writes the table with which `libunwind` finds the unwind information of a static executable.

The build id is the first 20 bytes of a BLAKE3 hash of the options, of each input in order, of the contents of the
sections rt adds and of the manifest with zeros in place of the id. The hash of an input is that of the hashes of its
pieces of 1 MiB, which several threads make. It is known before the link, so the manifest inside the executable can hold
it, and it does not depend on where the files are.

## Inputs with musl

```text
<sysroot>/lib/rcrt1.o <sysroot>/lib/crti.o
<app objects> <std objects> rt-sections.o <rt-std libraries> <ffi libraries>
librt_runtime.a <sysroot>/lib/libunwind.a <sysroot>/lib/libc.a <sysroot>/lib/crtn.o
```

`<sysroot>` is `sysroot/musl-<target>` of the toolchain. The libraries of rt and the std objects are in
`lib/rt/<target>-<libc>/`. `rt-sections.o` is not a file: `rtc-link` makes it in memory (`sections.md`).

## Inputs with glibc

```text
Scrt1.o crti.o <app objects> <std objects> rt-sections.o <rt-std libraries> <ffi libraries>
librt_runtime.a libgcc_s.so.1 libm.so.6 libc.so.6 libc_nonshared.a <loader> crtn.o
```

The files of glibc come from the system: `usr/lib/<architecture>-linux-gnu`, `usr/lib64` or `usr/lib`, the first that has
`Scrt1.o`. The shared libraries are named directly, without the linker script `libc.so`.

## Release builds

`librt_runtime.bc` is not an input of the link: with `--lto full` its code is in the `<app objects>`, and
`librt_runtime.a` gives only what `rustc` keeps outside the bitcode, as the functions of `compiler_builtins`. With
`--pgo-generate`, `librt_profile.a` goes after `librt_runtime.a`.

## The symbols of the crates

An `<ffi libraries>` archive shows the others only its symbols that start with `rt_ffi_`. The rest are its own: they
resolve inside the archive, and the same name elsewhere is another symbol. A crate has the standard library of the Rust
that compiled it, and the runtime has its own.

## What the linker refuses

Each problem is a `build::link`. The message names the file and, for a relocation, the section, the place and the symbol. All the symbols without
definition are reported together. The linker refuses an indirect function (`STT_GNU_IFUNC`) defined in the program, code
that is not position-independent, compressed debugging information, relocations without addends, `.ctors` and `.dtors`,
thin archives and archives without a table of symbols.

## Identical code

Identical code folding is not used: `wild` does not list it among its features, and the merging of identical
instantiations removes the duplicates that generic code produces.
