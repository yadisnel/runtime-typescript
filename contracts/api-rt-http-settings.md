# Contract: settings of the server in rt.toml

What `rt.toml` says of the addresses and the limits of a server, and the folders of its hosts. The functions and the
classes are in [the contract of the server](api-rt-http-server.md).

### `[[redirects]]`

```ts
[[redirects]]
source = "/blog/:slug"
destination = "/posts/:slug"
permanent = true
has = [{ type = "host", value = "old.example.com" }]
```

The first rule that fits is followed, in the order of `rt.toml`; `permanent` gives 308, otherwise 307. A parameter `:name`
takes a segment, and `:name*`, at the end, the rest of the path. Each condition of `has` has a `type`: `host` with its
`value`, or `header`, `cookie` or `query` with a `key` and an optional `value`. The query of the request goes to the
destination after its own. A destination that is a path never leads to another host, whatever the parameters hold.

A bar at the end of `source` changes nothing: the rule takes the path with it and without it. A redirect to the path that
the client has asked for is left out. In the query of `destination`, the `&` and the `+` of a parameter go encoded. The
`host` of a condition is that of `ctx.url`, so behind a trusted proxy it is the one that the proxy says.

### `[[rewrites]]`

```ts
[[rewrites]]
source = "/docs/:path*"
destination = "https://docs.example.com/:path*"
```

Internal rewrites change the matched route; external ones proxy with the HTTP client and stream the response.

The destination of an external one is a URL of `http` or `https` with a host, an optional port and no user, and its host
has no parameters. The project wrote it, so it may be a private address, unless `http.client.deny` has it.

- The parameters go in the form of a URL, so none of them changes the host, begins a query or adds a parameter to one. A
  value with a segment that a server may read as `.` or `..`, also as `%2e` or after a `%2F`, gets a `400`.
- The body goes on as it comes, up to `limits.body`, and so does the answer. The other server has `limits.request_timeout`
  to begin its answer, without the time that the client takes to send the body.
- The fields of a connection end at each side: `Connection` and those that it names, `Keep-Alive`, `Proxy-*`, `TE`,
  `Trailer`, `Transfer-Encoding` and `Upgrade`, so no WebSocket goes through a rewrite. `Host` is that of the destination.
  `X-Forwarded-For`, `X-Forwarded-Proto` and `X-Forwarded-Host` say the client, the scheme and the host of the request as
  `ctx` would have them: what came in `Forwarded` and `X-Forwarded-*` counts only from a proxy of `server.trust_proxy`, and
  does not go on as it was.
- A redirect of the other server goes to the client.
- The answer gets the headers of `[security]` that it does not have, as those of the program, except the usual
  `Content-Security-Policy`: the pages of another server may load what that one does not allow. A policy that the project
  writes in `security.csp` goes to the answers of the other server that have none.
- The client gets a `502` when the other server does not answer or breaks the protocol, and a `504` when it is late. An
  answer that breaks after it has begun is cut.

### `[routing]`

```ts
[routing]
trailing_slash = "never"
base_path = "/app"
hosts = ["example.com", "api.example.com"]
```

With `trailing_slash = "never"`, `/about/` goes with 308 to `/about`; with `"always"`, the contrary, except for a last
segment with a dot. The paths under `/_rt/` stay as they are. Without the key both are served. The application is under
`base_path`: the program sees the paths without it, and what is outside gets a 404.

### `host folders`

```ts
src/routes/(host=api.example.com)/…
```

The routes of one host, which is the one of `ctx.url` without its port. A request finds the routes of its host first, and
then those outside the folders of hosts, which are for any host. Two hosts may serve the same path. The folder is directly
in `src/routes`, its host is written as in a URL (in lower case, without a port) and it is in `[routing] hosts`: anything
else does not compile (`route::host`).

### `[limits]`

```ts
[limits] body = "1MiB"; headers = "64KiB"; header_count = 100; h2_streams = 100; header_timeout = "5s"; idle_timeout = "75s"; request_timeout = "30s"
```

The limits with their defaults. A request whose program does not answer in `request_timeout`, counted from when
the request is whole, gets the status 504; what the program answers later goes to nobody.

While output waits for a client, the client has to take at least 8 KiB of it, or all that is left, in each
`limits.idle_timeout`. One that takes less loses the connection, or only the stream in HTTP/2 when what is closed is its
window. The time does not count while nothing waits to be sent.

A connection whose client does not read stops being read once 1 MiB of its output waits for the socket, and none of the
requests that had arrived starts until that output is taken. The answers go whole, and in the order of the requests in
HTTP/1.1. What waits for a window of HTTP/2 does not count, since the client opens the window with frames that the server
has to read; `limits.h2_streams` answers at most wait there.

A connection of HTTP/1.1 runs 16 requests at once, and none starts while 1 MiB of answers waits for the client. A client
that does not read leaves in memory at most 1 MiB, the answer that is being written and 16 more.

Only `GET`, `HEAD`, `OPTIONS` and `TRACE` run at the same time. A request with another method starts when the ones before
it have their answer, and those behind it wait for its own.

### `[limits.h2]`

```ts
[limits.h2] resets_per_second = 100; pings_per_second = 10; settings_per_second = 10; window_updates_per_second = 1000; other_frames_per_second = 100; hpack_table = "4KiB"
```

HTTP/2 abuse limits with their defaults. A client has a second of each kind and gets it back as the time passes. The
resets are those of the client, those that its errors cause and each list of fields that gets a `431`. A frame of data of the
server gives the client two `WINDOW_UPDATE` that do not count. The others are `PRIORITY`, `PRIORITY_UPDATE`, `GOAWAY`,
unknown types and `DATA` without data or end.

### `[limits.multipart]`

```ts
[limits] multipart_parts = 100; multipart_files = 10; multipart_part = "1MiB"
```

How many parts a multipart body has, how many of them are files, and how long each one is: by default, up to `limits.body`.
`formData` and `ctx.body` of a request throw an `HttpError` with the status 413 for a form with more.
