+++
severity = "error"
summary = "A crate needs a C library that has no static archive."
help = "Build with `--libc gnu`, or give the crate a static archive of the library."
+++

By default rt builds one executable with everything inside, which runs on any Linux. A C library can only go inside when
it comes as a static archive, a file such as `libpq.a`. The system loads a shared library such as `libpq.so` when the
program starts, so it has to be installed on every machine that runs the program.

With `--libc gnu` the executable loads the C library and the shared libraries of the system where it runs.
