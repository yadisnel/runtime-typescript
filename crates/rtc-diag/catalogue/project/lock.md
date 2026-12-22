+++
severity = "error"
summary = "The lock file `rt.lock` has something wrong."
help = "Restore the file from your repository, or remove it and run `rt update` to resolve the versions again."
+++

`rt.lock` fixes the exact version and the checksum of every package of your project, so that every machine builds the
same program. rt writes the file and nobody edits it by hand. A merge of two branches can leave it with conflict marks
or with one package twice.

```toml
version = 1

[[package]]
name = "@atbion/dates"
version = "2.1.0"
source = "registry+https://registry.rt.atbion.com"
checksum = "sha256:9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08"
dependencies = []
```
