+++
severity = "error"
summary = "`rt.lock` would change, and `--locked` does not let it."
help = "Run `rt check` without `--locked` and commit `rt.lock`."
+++

`--locked` is for continuous integration: the build takes the versions of the file of the repository or stops. The file
does not match `rt.toml`, because somebody changed the dependencies and did not commit it, or it does not exist.
