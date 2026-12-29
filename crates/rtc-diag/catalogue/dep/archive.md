+++
severity = "error"
summary = "A package breaks a rule of the archives."
help = "Tell the author of the package."
+++

The archive of a package has regular files with paths inside the package, and `rt.toml` at its root with the name and the
version that it was published with. rt stores nothing of an archive that is not like that.
