# Quickstart: 017 Debugging and stack traces

```sh
rt build && rt debug dist/app
perf record -g --call-graph fp ./dist/app & ; perf report
kill -QUIT <pid>
```
