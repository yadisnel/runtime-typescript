+++
severity = "error"
summary = "An import goes against a rule of `[boundaries]`."
help = "Import from a layer or a package that the rule takes, or change the rule."
+++

`[boundaries]` in `rt.toml` says what each layer of a package may import. `[workspace.boundaries]` says the same for the
packages of a workspace. The note has the rule and its line. `rt check --boundaries --explain <file>` prints the layer of
a file.
