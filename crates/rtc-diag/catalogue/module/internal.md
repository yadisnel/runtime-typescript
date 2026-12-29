+++
severity = "error"
summary = "A name marked `@internal` is used outside its package."
help = "Use another export of the package, or ask its author for one."
+++

`@internal` in the documentation of an export keeps it for the modules of its own package, even when an entry point of the package exports it. The mark goes with the name through the modules that export it again.
