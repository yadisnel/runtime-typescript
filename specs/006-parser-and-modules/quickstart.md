# Quickstart: 006 Parser and module graph

```sh
cargo test -p rtc-syntax -p rtc-resolve
cargo bench -p rtc-resolve graph_modules_200
rt check --graph                 # prints the graph of the current project (040)
```
