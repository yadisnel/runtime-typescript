# Contract: `rt dev`

The command, its endpoints and the client protocol.

### `rt dev`

```ts
rt dev [--port <n>] [--host <h>] [--cores <n>] [--open] [--no-reload] [--inspect]
```

Builds with Cranelift, starts the executable, watches `src/`, `assets/`, `rt.toml`, `rt.config.toml`, `migrations/`,
the files of the collections and the packages of the project that are in folders, with inotify, and on each change rebuilds the affected modules, relinks,
starts the new process with the listening sockets handed over and stops the old one when the new one is ready.
Prints the build time and the URL; shows compile errors in the terminal and in the browser overlay.

| Option | What it does |
| --- | --- |
| `--port <n>` | the port, in place of `server.port` and of the variable `PORT` |
| `--host <h>` | the address to listen on, in place of `server.hostname`; the endpoints of development then answer to any machine that reaches the port |
| `--cores <n>` | the cores of the program, in place of `server.cores` and of the variable `RT_CORES` |
| `--open` | opens the URL in the browser once the first process is ready |
| `--no-reload` | the browser keeps its page after a change; the overlay still shows the errors |
| `--inspect` | see below |

The program is in the terminal of `rt dev`: it writes to the same outputs. A process that ends on its own before it is
ready is a failed start: the old one, if there is one, keeps serving. One that ends later is said with its exit code, and
the next change starts another. A program without a `fetch` or a route never says that it is ready: it runs until it ends,
its end with the code 0 is no error, and a change ends the one that runs and starts another.

### The process of a program under `rt dev`

`rt dev` starts the executable in the folder of the project, with the arguments of the program alone. `RT_CONFIG` names its
`rt.config.toml` when there is one and the variable is not set. A server applies the files of `migrations/` that its
database does not have before it serves, unless `rt.toml` has `migrate = false` in `[database]`; when one fails, the process
before goes on. These variables are for a development build alone:

| Variable | What it holds |
| --- | --- |
| `RT_DEV_SOCKET` | the path of the Unix socket where `rt dev` answers the browser |
| `RT_DEV_BUILD` | the number of the build that the pages are of, from 1; a process that only has other style sheets keeps the one before |
| `RT_DEV_HOST` | the address of `--host` |
| `RT_DEV_HANDOVER` | the path of the socket where the process that serves hands its listeners over, as `--handover` says it; not set under `--inspect` |
| `NOTIFY_SOCKET` | where the program says that it is ready, with `READY=1` |

The program keeps a connection to `RT_DEV_SOCKET` whose first line is `control`. When it ends, `rt dev` has gone, and the
program shuts down as on `SIGTERM`.

### The files of `/_a/` under `rt dev`

The program has all of them in the folder next to its executable, none inside, and as they are in the project:
an image has no other sizes, a font has all its characters and no file has a compressed form. The folder keeps the files of
the builds before until the next `rt dev`, because the process that serves meanwhile still needs them.

A change is only of the style sheets when every file that changed since the build that serves ends in `.css`, and the
program has the same sheets with the same classes. Another process starts with the new files, and the pages get `css`
messages. When only the code of islands changed, they get an `hmr` message, with those `css` messages if there are any.
After any other change they reload.

### `dev overlay`

```ts
<script src="/_rt/dev/client.js?build=<n>"></script> injected in HTML responses
```

The development client: a WebSocket to `/_rt/dev/ws`, the error overlay with the diagnostic and the code frame, full
reloads for server changes and hot replacement of island modules keeping signal state. The program adds the script before
the last `</body>` of each whole answer of type `text/html`, or at its end when it has none, with the nonce of its
`Content-Security-Policy` when the policy has one. A page that the program gives in chunks gets it after the last chunk.
An answer with `Content-Encoding` goes as it is.

### `/_rt/dev/ws`

```ts
GET /_rt/dev/ws (WebSocket)
```

Messages `{ type: "ready", build }`, `{ type: "building" }`, `{ type: "error", diagnostics }`, `{ type: "reload" }`,
`{ type: "hmr", islands: [{ url, before }] }`, `{ type: "css", url, before }`; only in development builds and only from
loopback unless `--host` is given.

- `ready` is the first message of each connection. `build` is the number of the build that serves: a page of another build
  reloads. It is `null` under `--no-reload`.
- `reload` goes to the pages that are connected when another process serves. The connections of the process before end
  with it, so a page may miss the message; it reads the new build in the `ready` of its next connection.
- A browser keeps connections open with the process before, which answers its `GET` with a 307 to the same address, and the
  browser asks the new one. The page loads once. Any other client gets the answer of the process before.
- `error` stays until the next `ready` or `reload`, and a page that connects meanwhile gets it after `ready`. Each
  diagnostic is the object of `--format json` with `frame`, the text that the terminal shows without colours.
- `css` says that a style sheet has another text, which is at `url`; `before` has the addresses of its other texts since
  the build of the page. The page loads the new one next to each link to one of those, and takes the old link away when
  the new sheet is there. The message goes after `ready`, also to a page that connects later, and no page gets it under
  `--no-reload`.
- `hmr` says that islands have other code. `url` is the place of each one, as `data-i` has it, and `before` has its other
  places since the build of the page. The page gets it when each file that changed is a style sheet or a module that the
  server reaches only through modules whose values are all islands, and the build has the same islands, with the same
  props, texts and runtime. Each island of the page takes its new code and keeps what `client-runtime.md` says, and a page
  whose new code fails reloads. It goes after `ready` like `css`, and never under `--no-reload`.
- `building` is sent when a build starts, and a build that fixes the errors without changing the program is followed by
  `ready`.

The client connects again after its connection ends, waiting from 50 ms up to 1 s between attempts. The request needs an
`Origin` whose host is that of `Host`: a page of another site cannot read the messages. Unless `--host` is given, `Host`
has to be `localhost`, a name that ends in `.localhost` or a loopback address, because the name of another site may lead
to this machine. Another request gets 403, and one that asks for no WebSocket gets 426.

The program answers the handshake and passes the bytes of the WebSocket between the browser and `RT_DEV_SOCKET`, on a
connection whose first line is `socket`. `rt dev` reads and writes the frames.

### `/_rt/dev/client.js`

```ts
GET /_rt/dev/client.js
```

The development client, with `Cache-Control: no-store`; the same access as `/_rt/dev/ws`.

### `rt dev --inspect`

```ts
rt dev --inspect
```

Starts the process under `gdbserver` on `127.0.0.1:9229` and prints the `gdb` command that connects to it with the pretty
printers. The program waits for the debugger before its first instruction. Each change ends the process that runs
and starts another, without a handover: a stopped process could not hand anything over.
