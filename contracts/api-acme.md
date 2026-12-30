# Contract: automatic HTTPS

Configuration, behaviour and command.

### `[tls] mode`

```ts
[tls] mode = "auto" | "files" | "off"; cert = "/etc/app/cert.pem"; key = "/etc/app/key.pem"; http_port = 80; domains = ["shop.example", "www.shop.example"]; email = "ops@shop.example"; ca = "letsencrypt" | "letsencrypt-staging" | "zerossl" | <directory URL>; ca_roots = "/etc/app/ca.pem"; storage = "dir:/var/lib/app/acme"; storage_key = "ACME_STORAGE_KEY"; ca_account = "<id>"; ca_account_key = "ACME_CA_KEY"
```

`auto` obtains and renews certificates with ACME; `files` reads `cert`, with the chain, and `key`, both in PEM;
`off` serves plain HTTP. Without `mode` it is `files` when the project has `cert`, and `off` when it does not: a server
behind a proxy has no certificate. `rt dev` serves plain HTTP whatever the project says.

TLS is on `server.port`, which is 443 with `auto` when the project says no other, with HTTP/2 and HTTP/1.1, as the client asks with ALPN. Its requests have a URL
with `https`.

A path that is not absolute starts at the folder where the process runs. The files of `files` are looked at every minute.
When they change, the next handshakes have the new certificate and the open connections go on; two files that do not go
together leave the one before, with a warning in the log.

`http_port` is the port of plain HTTP that redirects to HTTPS with `308`, and `0` is none. It is 80 with `auto` and none
with `files`. A client that comes to `http_port` without a port in `Host` goes to 443, where the machine leads to the
server, and one with a port goes to `server.port`. A server that cannot listen there says so in the log and goes on with HTTPS.

`ca_roots` is the PEM of the certificates that sign the one of a private authority. Without it, the authority needs a
certificate that the system knows.

`ca_account` and `ca_account_key` are the account of a customer (RFC 8555, section 7.3.4), which `zerossl` and other
authorities ask for. `ca_account_key` names the environment variable or the secret file with the key in base64url. An
authority that needs them and does not have them is an error that says so.

Until the first certificate, the server gives one that it signs itself.

### `ACME challenges`

```ts
`tls-alpn-01` on port 443 and `http-01` on port 80
```

`tls-alpn-01` is answered by the TLS layer of every core; `http-01` by a reserved route `/.well-known/acme-challenge/` on port 80, which otherwise redirects to HTTPS.

`http-01` needs `http_port`, and that port 80 of the domain leads to it. The first of the two that the authority has is
used. A domain that starts with `*.` is refused with its name,
because both kinds prove one name only. A connection of `tls-alpn-01` is asked for no certificate of its client, and
ends after its handshake. An error of validation has the domain and the words of the authority.

### `renewal`

```ts
core 0, 30 days before expiry, with jitter
```

Renewal runs on core 0 of one process. The processes that share the folder take turns with a lock of the system on a file
of it, which is free again when its owner ends, so a folder on the network needs a file system with locks. The others look
at the folder every 5 seconds. They show the proofs of the one that asks, because a balancer may lead the authority to any
of them, and it waits 7 seconds before it tells the authority to look. Every core serves the new certificate at once, and
every process takes it from the folder when its own time to renew comes.

A certificate that lasts less than 90 days is renewed when a third of its validity is left. The jitter is up to a tenth
of the time to the end. After a failure the next attempt waits one minute, and each failure doubles the wait up to 12
hours. In the last 7 days, or in the last tenth of a shorter validity, the longest wait is one hour and each failure is
logged as an error, as it is while there is no certificate. No attempt comes before the `Retry-After` of the authority.

### `account and key storage`

```ts
sealed with the key of `[tls] storage_key` (from the environment or Vault)
```

The ACME account key and certificate keys are stored sealed in the directory; never in logs.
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
response, the failure is logged as an error, and a new certificate is asked for at once. A certificate whose authority
has no OCSP server has nothing to staple.

### `rt tls status`

```ts
rt tls status [--json]
```

The domains, the issuer, the end of the certificate, the last attempt to renew it and its result. The server writes them in
`status.json`, in the folder of `storage`, after each attempt, and the command reads the file: it also answers when the
server is stopped. With `files` it reads the certificate. It reads the `rt.toml` of the project; `--cert <path>` and
`--storage <path>` are for a machine without the project. It ends with 1 when the certificate has ended or there is none.
