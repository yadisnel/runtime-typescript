# Contract: automatic HTTPS

Configuration, behaviour and command.

### `[tls] mode`

```ts
[tls] mode = "auto" | "files" | "off"; domains = ["shop.example", "www.shop.example"]; email = "ops@shop.example"; ca = "letsencrypt" | "letsencrypt-staging" | "zerossl" | <directory URL>; storage = "dir:/var/lib/app/acme" | "storage"
```

`auto` obtains and renews certificates with ACME (D-042); `files` reads PEM paths; `off` serves plain HTTP (allowed only on loopback unless explicitly set, 056).

### `ACME challenges`

```ts
`tls-alpn-01` on port 443 and `http-01` on port 80
```

`tls-alpn-01` is answered by the TLS layer of every core; `http-01` by a reserved route `/.well-known/acme-challenge/` on port 80, which otherwise redirects to HTTPS.

### `renewal`

```ts
core 0, 30 days before expiry, with jitter
```

Renewal runs on core 0 of one process (the leader of 044 when several replicas share storage); the new certificate reaches every core with `TlsServerConfig.reload` and every process through the shared storage.

### `account and key storage`

```ts
sealed with the key of `[tls] storage_key` (from the environment or Vault)
```

The ACME account key and certificate keys are stored sealed (046) in the directory or in `rt:storage`; never in logs.

### `OCSP stapling`

```ts
stapled responses refreshed every 12 hours
```

Responses for the active certificates are fetched and stapled by every core.

### `rt tls status`

```ts
rt tls status [--json]
```

Through the admin socket: domains, issuer, expiry, last renewal attempt and its result.
