+++
severity = "error"
summary = "The project has native code that its `[security]` does not allow."
help = "Remove the dependency, or add its name to `security.native_allow` with `native = \"allow-list\"`."
+++

The code of a crate and of a C library runs without the checks of rt: an error in it can break the memory of the program.
A project says in `rt.toml` which ones it accepts:

```toml
[security]
native = "allow-list"
native_allow = ["image-tools"]
```

With `native = "deny"` it accepts none. `rt check --security` lists the crates that take part in the program, also those that
another one needs, with how many times each one says `unsafe`.
