+++
severity = "error"
summary = "The toolchain does not have the files to build for this target."
help = "Run `rt upgrade --reinstall`, which installs the files of every target again."
+++

An executable needs the runtime, the standard library and the C library compiled for its architecture. The toolchain
brings them for `linux-x64` and `linux-arm64`, so either one builds from any machine. This error says which file is not
there. It happens when a toolchain was copied by hand or part of it was deleted.

With `--libc gnu` the C library is the one of your system, and the error names the file of its development package that
is missing. `rt doctor` says where rt looks for it.
