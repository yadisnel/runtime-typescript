# Contract: `rt dev`

The command, its endpoints and the client protocol.

### `rt dev`

```ts
rt dev [--port <n>] [--host <h>] [--cores <n>] [--open] [--no-reload] [--inspect]
```

Builds with Cranelift, starts the executable, watches `src/`, `assets/`, `rt.toml`, `rt.config.toml` and `migrations/` with inotify, and on each change rebuilds the affected modules, relinks, starts the new process with the listening sockets handed over (D-022) and stops the old one when the new one is ready. Prints the build time and the URL; shows compile errors in the terminal and in the browser overlay.

### `dev overlay`

```ts
<script src="/_rt/dev/client.js"></script> injected in HTML responses
```

The development client: a WebSocket to `/_rt/dev/ws`, the error overlay with the diagnostic and the code frame, full reloads for server changes and hot replacement of island modules keeping signal state.

### `/_rt/dev/ws`

```ts
GET /_rt/dev/ws (WebSocket)
```

Messages `{ type: "building" }`, `{ type: "error", diagnostics }`, `{ type: "reload" }`, `{ type: "hmr", islands: [{ id, url }] }`, `{ type: "css", url }`; only in development builds and only from loopback unless `--host` is given.

### `rt dev --inspect`

```ts
rt dev --inspect
```

Starts the process under `gdb` server on port 9229 with the pretty printers of 017.
