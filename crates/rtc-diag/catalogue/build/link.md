+++
severity = "error"
summary = "The linker cannot join the files of the program."
help = "When the error names a crate you import, build that crate again for the target."
+++

The last step of a build joins the compiled modules, the standard library and the crates you import into one executable.
This error names the file with the problem and says what is wrong in it. The usual case is a crate that uses a function
no file has, for example because its static archive was built without one of its parts, or for another architecture.

The modules of your program and the files of rt always fit together. If the error names one of them, the toolchain or its
cache is damaged: `rt clean` empties the cache and `rt upgrade --reinstall` installs the toolchain again.
