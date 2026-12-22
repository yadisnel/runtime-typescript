+++
severity = "error"
summary = "The manifest `rt.toml` has something wrong."
help = "Correct the key or the value at the marked place."
+++

`rt.toml` describes your project: its name, its version, its dependencies and the settings of the server. rt reads it
whole and refuses the keys it does not know, because a misspelled key would leave a setting as it was and nobody would
notice. When a similar key exists, the message suggests it.

```toml
[server]
port = 8080
```
