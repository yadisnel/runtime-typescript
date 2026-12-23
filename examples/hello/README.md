# hello

The smallest server: a text at `/`, a JSON at `/json` and a 404 for the rest. It listens on the port of `rt.toml`, or
on the one of the variable `PORT`.

```sh
rt build && ./dist/hello
curl localhost:3000/json
```
