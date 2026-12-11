# Contract: `fetch`

The client entry point.

### `fetch`

```ts
function fetch(input: string | URL | Request, init?: RequestInit): Promise<Response>;
```

The client of 034 under the Fetch standard: redirects, `AbortSignal`, streaming bodies, TLS with the roots of D-049; no CORS checks (server side); cookies are not stored unless a cookie jar from `rt:http` is passed in `init.jar`.
