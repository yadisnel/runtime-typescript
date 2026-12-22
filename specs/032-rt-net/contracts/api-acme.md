# Contract: automatic HTTPS

Configuration, behaviour and command.

### `[tls] mode`

```ts
[tls] mode = "auto" | "files" | "off"; domains = ["shop.example", "www.shop.example"]; email = "ops@shop.example"; ca = "letsencrypt" | "letsencrypt-staging" | "zerossl" | <directory URL>; storage = "dir:/var/lib/app/acme" | "storage"; storage_key = "ACME_STORAGE_KEY"; ca_account = "<id>"; ca_account_key = "ACME_CA_KEY"
```

`auto` obtains and renews certificates with ACME (D-042); `files` reads PEM paths; `off` serves plain HTTP (allowed only on loopback unless explicitly set, 056).

`ca_account` and `ca_account_key` are the account of a customer (RFC 8555, section 7.3.4), which `zerossl` and other
authorities ask for. `ca_account_key` names the environment variable or the secret file with the key in base64url. An
authority that needs them and does not have them is an error that says so.

### `ACME challenges`

```ts
`tls-alpn-01` on port 443 and `http-01` on port 80
```

`tls-alpn-01` is answered by the TLS layer of every core; `http-01` by a reserved route `/.well-known/acme-challenge/` on port 80, which otherwise redirects to HTTPS.

The first of the two that the authority has is used. A domain that starts with `*.` is refused with its name,
because both kinds prove one name only. An error of validation has the domain and the words of the authority.

### `renewal`

```ts
core 0, 30 days before expiry, with jitter
```

Renewal runs on core 0 of one process (the leader of 044 when several replicas share storage); the new certificate reaches every core with `TlsServerConfig.reload` and every process through the shared storage.

A certificate that lasts less than 90 days is renewed when a third of its validity is left. The jitter is up to a tenth
of the time to the end. After a failure the next attempt waits one minute, and each failure doubles the wait up to 12
hours. In the last 7 days, or in the last tenth of a shorter validity, the longest wait is one hour and each failure is
logged as an error, as it is while there is no certificate. No attempt comes before the `Retry-After` of the authority.

### `account and key storage`

```ts
sealed with the key of `[tls] storage_key` (from the environment or Vault)
```

The ACME account key and certificate keys are stored sealed (046) in the directory or in `rt:storage`; never in logs.
`storage_key` names the environment variable or the secret file with the base64 of 32 bytes. A sealed record is `rtk1`,
the 12 bytes of its nonce, and the record sealed with AES-256-GCM, with the name of the record as associated data. A
record that was changed, renamed or sealed with another key is not read. The directory has the mode 700 and its files
the mode 600.

### `OCSP stapling`

```ts
stapled responses refreshed every 12 hours
```

Responses for the active certificates are fetched and stapled by every core. A response is checked before it is stapled,
and only one that says good is. It is refreshed after 12 hours, or at half of what is left of it when that comes first,
and one hour after a failure. After a failure the last response is stapled until its end. A revoked certificate has no
response, and the failure is logged as an error. A certificate whose authority has no OCSP server has nothing to staple.

### `rt tls status`

```ts
rt tls status [--json]
```

Through the admin socket: domains, issuer, expiry, last renewal attempt and its result.
