# Contract: the registry

Commands of `rt` and the HTTP API and pages of the registry.

### `rt publish`

```ts
rt publish [-p <member>] [--dry-run] [--registry <name>]
```

Packs the package source (the files of `package.include`, by default `src/**`, `README.md` and `LICENSE*`, and always `rt.toml`), checks it and uploads it with the user's token over TLS; versions are immutable. `-p` chooses a member of a workspace.

What starts with a dot, `dist/` and `node_modules/` are never packed, and a link among the files is refused. The manifest of the archive says what others can have: a member of the workspace becomes the requirement `^` of its version, a dependency of `[workspace.dependencies]` its own text, one with `path` or `git` its `version`, and `[dev-dependencies]` is left out. A name without a scope, a dependency with `path` or `git` and no `version`, and one of another registry are refused.

The check is that of `rt check` over the files of the archive alone, with its dependencies from the registry, so a file that is missing in it is found here. When `rt test` exists the tests of the project run too.

`--dry-run` leaves the archive in `.rt/publish/<name>-<version>.tar.zst`, prints each file with its size and sends nothing.

In a workflow of GitHub with the permission `id-token: write` and without `RT_REGISTRY_TOKEN`, it asks GitHub for the identity of
the workflow and changes it for a token of this package (`trusted publishing`). The registry checks the package before it
answers, for five minutes at most, and `rt publish` waits for it.

### `rt unpack`

```ts
rt unpack <archive> [--out <dir>]
```

Checks the archive of a package by the rules and prints what its manifest says as one JSON value. With `--out` it
writes the files in that folder, which must not exist. It ends with 1 and the reason when the archive is not one that a
registry takes: besides the rules of `rt publish` for the manifest, a file that `package.include` does not name is refused.
The registry runs it in the container that checks each upload.

```json
{
  "name": "@acme/dates", "version": "2.1.0", "description": "…", "license": "MIT", "repository": "…",
  "keywords": ["time"], "rt": ">=1.0", "dependencies": { "@acme/zones": "^1.2" }, "readme": "…",
  "publisher": { "repository": "acme/dates", "workflow": "release.yml" },
  "files": [{ "path": "rt.toml", "size": 120 }]
}
```

`publisher` is `null` without `[publishing] github`, and `readme` is empty without a `README.md`. The needs of Rust
(`crate`) are not in `dependencies`.

It also refuses a name without a scope, `[dev-dependencies]`, a dependency of a folder, of git or of another registry, a
file with a part that starts with a dot, `dist` or `node_modules`, a description, a license or a repository of more than 300
characters, more than 10 keywords or one of more than 40 characters, and a `README.md` of more than 512 KiB.

### `rt yank`

```ts
rt yank <name>@<version> [--undo] [--registry <name>]
```

Marks a version so new resolutions skip it; existing locks keep working.

### `rt login`

```ts
rt login [--registry <name>]
```

Starts the device flow of RFC 8628: it prints the page and the code, and waits until the person ends in a browser. The token goes to the system keyring (Secret Service) through `secret-tool`, the program of libsecret, and without it to `~/.rt/credentials.toml` with mode 600. `RT_REGISTRY_TOKEN` is used in place of both. A token goes only to an address with TLS or of this machine, and never to a message.

### `rt logout`

```ts
rt logout [--registry <name>]
```

Asks the registry to cancel the token (`DELETE /api/v1/tokens/current`) and forgets it on this machine, whatever the registry answers.

### `GET /api/v1/packages/{scope}/{name}`

```ts
GET /api/v1/packages/{scope}/{name}
```

Package metadata: versions with checksums, `rt` requirement, dependencies, yanked flags, publish dates, readme, license. The scope of a package without one is `_` in every path.

```json
{
  "name": "@acme/dates",
  "description": "…", "license": "MIT", "readme": "…",
  "versions": [
    {
      "version": "2.1.0",
      "checksum": "sha256:…",
      "rt": ">=1.0",
      "dependencies": { "@acme/zones": "^1.2" },
      "yanked": false,
      "published": "2026-12-29T10:00:00Z",
      "provenance": "verified",
      "signature": { "key": "ed25519:0123456789abcdef0123456789abcdef", "value": "<base64>" }
    }
  ]
}
```

A name that the registry does not have answers 404. `rt` and `yanked` may be absent.

`provenance` is `verified` when the registry checked the statement of the version (`provenance` below) and `unverified` in any other case. `signature` is the Ed25519 signature of these lines, each with its end of line: `rt-registry-v1`, the name, the version, the checksum, `published` and `provenance`. `rt` refuses with `dep::signature` a version that has none, whose key is not among those of the registry, that was published out of the dates of its key, or whose signature is of other lines. It checks it when it chooses a version and when it downloads an archive, and `rt.lock` has the key in `signer`. A locked package arrives only with that key and the `provenance` of the lock; `rt update` accepts others.

### `GET /api/v1/packages/{scope}/{name}/{version}/archive`

```ts
GET /api/v1/packages/{scope}/{name}/{version}/archive
```

The source archive (`.tar.zst`), immutable, `Cache-Control: immutable`.

### `GET /api/v1/packages/{scope}/{name}/{version}/ir/{target}`

```ts
GET /api/v1/packages/{scope}/{name}/{version}/ir/{target}?toolchain=<v>
```

The cached IR of the reference build for a toolchain version, with its hash.

`target` is `linux-x64` or `linux-arm64`; any other one, and a version without a build that passed, is a 404. The hash is in the header
`Repr-Digest` (RFC 9530): `sha-256=:<base64>:`. The answer is `Cache-Control: immutable`.

The archive (`.tar.zst`, up to 128 MiB) has the folder of the version in the cache, `v<cache-version>/…`, after a
development build of a program that imports the package. `Rt-Signature` has the identifier of a key of the registry, the
instant of the build and the Ed25519 signature in base64, with spaces between them. The signature is of these lines, each
with its end of line: `rt-registry-ir-v1`, the name, the version, the checksum of the source, the target, the version of
rt, the checksum of the archive and the instant.

### `PUT /api/v1/packages/{scope}/{name}/{version}`

```ts
PUT /api/v1/packages/{scope}/{name}/{version}
```

Upload with a bearer token with publish rights on the scope; the registry verifies, queues the reference build and answers 202 with the checksum of what it received: `{ "checksum": "sha256:…" }`. A refusal, here and in the other calls, is a problem of RFC 9457 whose `detail` is for the person: 403 without rights on the scope, 409 for a version that exists, 422 for a package with diagnostics.

The body is `application/zstd`, of 20 MiB at most (413). The registry runs `rt unpack` and `rt check` on it in a container. The name
and the version of the manifest are those of the path (422). An upload that waits for more than five minutes gets a 503, and
can be sent again. Two uploads of the same version at the same time leave one of them with a 409.

### `PUT /api/v1/packages/{scope}/{name}/{version}/yanked`

```ts
PUT /api/v1/packages/{scope}/{name}/{version}/yanked
```

`{ "yanked": true }` withdraws the version and `false` brings it back; 204. It needs a token with the action `yank` on the scope.
Nothing else of a version ever changes.

### `POST /api/v1/device/code`

```ts
POST /api/v1/device/code
```

The device authorization request of RFC 8628 (section 3.1) with `client_id=rt`, in a form. The answer has `device_code`, `user_code`, `verification_uri`, `expires_in` and `interval`.

### `POST /api/v1/device/token`

```ts
POST /api/v1/device/token
```

The token request of RFC 8628 (section 3.4). It answers `access_token`, or 400 with `error`: `authorization_pending`, `slow_down`, `access_denied` or `expired_token`.

The person opens `verification_uri`, signs in with their second factor, writes the code and chooses the scope of the token, its
actions (`publish`, `yank`) and how long it lasts, 90 days at most. A device code gives one token. The code of the person has
eight consonants without vowels nor letters that look the same, and is good for 15 minutes.

### `DELETE /api/v1/tokens/current`

```ts
DELETE /api/v1/tokens/current
```

Cancels the token of the request; 204.

### `GET /api/v1/search`

```ts
GET /api/v1/search?q=<text>&page=<n>
```

Full-text search over names, descriptions and keywords. The packages that fit best come first, and without `q` the last
ones that were published. `total` counts those of every page.

```json
{
  "total": 1,
  "page": 1,
  "packages": [
    { "name": "@acme/dates", "description": "…", "version": "2.1.3", "published": "2026-12-29T10:00:00Z" }
  ]
}
```

```json
{
  "total": 41, "page": 1,
  "packages": [{ "name": "@acme/dates", "description": "…", "version": "2.1.0", "published": "2026-12-29T10:00:00Z" }]
}
```

A page has 20 packages, those that fit best first, and `page` starts at 1. A package whose versions are all yanked is not
there. An empty `q` gives the last packages published.

### `GET /api/v1/advisories`

```ts
GET /api/v1/advisories?since=<timestamp>
```

The advisory feed used by `rt audit`: id, package, affected ranges, fixed version, severity, description.

```json
{
  "advisories": [
    {
      "id": "RTSA-2026-0001",
      "package": "@acme/dates",
      "affected": ">=2.0.0 <2.1.3",
      "fixed": "2.1.3",
      "severity": "high",
      "description": "…"
    }
  ]
}
```

`severity` is `low`, `medium`, `high` or `critical`; `fixed` is absent when no version has the correction. The `package` `rt`
is the toolchain itself: no package of a registry has a name without a scope.

With `since`, an instant of RFC 3339, only the advisories that are new or changed from then on.

### `POST /api/v1/advisories`

```ts
POST /api/v1/advisories
```

An administrator adds an advisory: the fields of the feed without `id`. The registry gives the number,
`RTSA-<year>-<four digits>`, and answers 201 with the advisory. The package has to exist (404) or be `rt`, and `affected` and `fixed` have to
be a requirement and a version (422). The caller is signed in on the web with a second factor.

### `PUT /api/v1/advisories/{id}`

```ts
PUT /api/v1/advisories/{id}
```

Changes the fields of an advisory. With `"withdrawn": true` it leaves the feed. 200 with the advisory.

### `POST /api/v1/scopes`

```ts
POST /api/v1/scopes
```

`{ "name": "acme" }` creates a scope whose owner is the person who asks, signed in on the web with a second factor; 201. An
organization is a scope with several members. 409 for a name that is taken or that looks like one that is: the names are
compared without hyphens and with the signs that look the same as one (`0` and `o`, `1`, `l` and `i`, `5` and `s`, `rn`
and `m`, `vv` and `w`, `cl` and `d`).
`rt`, `std`, the names that look like them and those that start
with `rt-` belong to the registry (403).

### `web pages`

```ts
GET /, /@{scope}/{name}, /@{scope}/{name}/{version}/docs, /search, /advisories, /account
GET /device, /account/scopes/{scope}, /account/link, /account/link/open, /advisories/new, /advisories/{id}
```

Server-rendered pages with `rt:ui`: package page with readme, versions, dependencies and the documentation generated by `rt doc`.
The page of a package shows the version that `rt add` takes, where it was built and how its reference builds ended. A readme
comes from somebody else: its HTML is text, its links lead only to the web and its pictures are their descriptions.

`/device` is the `verification_uri` of `rt login`. That page, `/account` and the scopes below it ask for a session and
then for the second factor. A session starts with GitHub or with a link that goes to an email address (`api-rt-auth.md`,
`magicLink`), when the registry has a server of mail. `/account/link` says that the link is on its way, the same for an
address with an account and for any other, and `/account/link/open` takes its token. A client asks for 60 links in an
hour at most, and gets a 429 for the others. Both ways lead to one account: that of the address, which GitHub has to
have verified. An administrator writes, changes and withdraws advisories in `/advisories/new` and `/advisories/{id}`.
The pages are in English and in Spanish, by the language that the browser asks for, and their forms work without
JavaScript.

The second factor is a passkey (`api-rt-auth.md`, `passkey`) or a code of an authenticator app, and it is good for 12
hours. An account without one makes its first there, in the 10 minutes after a sign-in: an older session signs in again
first. After that only a session that has shown the second factor in the last 10 minutes adds passkeys or takes them
out, in `/account`, and the last second factor stays. A key of an app that nobody had confirmed when the account got a
passkey opens nothing. The passkeys need JavaScript, and belong to the host of `APP_ADDRESS`, whatever host a request
says.

The answer of a passkey is good once, for 5 minutes and in the session that asked, and a wrong one spends its
`challenge` too. A session has one question at a time. The questions and the sessions are in the database, so the
cookie of a session that has ended opens nothing. A token of the API opens no page.

When the registry has a server of mail, the address of an account gets a message each time that a passkey is added or
taken out, and when an app is added. A message that cannot be sent leaves an error in the log and undoes nothing.

### `provenance`

```ts
POST /api/v1/packages/{scope}/{name}/{version}/attestations
```

In-toto statement with SLSA provenance, verified and signed by the registry.

The registry makes the statement of each version with its upload. From a workflow, the predicate has the repository, the
commit, the workflow and the run that the identity token says, and the version is `verified`. From a person, the builder is
`local` and the version is `unverified`. A version keeps its provenance for ever, because `rt.lock` has it.

`GET` on this path gives the envelopes: `{ "attestations": [<DSSE envelope>] }`, each with `payloadType`
`application/vnd.in-toto+json`, its `payload` in base64 and `signatures` with the `keyid` of the registry and `sig`. The signature is of the
pre-authentication encoding of DSSE v1.

`POST` adds the statement that a workflow made itself, with more in its predicate. It takes a token of trusted publishing of the same
run that published the version, or answers 403. The subject has to be the archive with its SHA-256, and the repository and the
commit those of the token, or it is a 422. It answers 201 with the envelope.

### `/.well-known/rt-registry-keys`

```ts
GET /.well-known/rt-registry-keys
```

The registry's public keys with validity dates.

```json
{ "keys": [{ "key": "<base64 of the 32 bytes>", "from": "2026-01-01T00:00:00Z", "until": "2027-01-01T00:00:00Z" }] }
```

`until` is absent for a key in use. The identifier of a key is `ed25519:` and the first 32 hexadecimal digits of the SHA-256 of its bytes. A key that is no longer in the list signs nothing, neither what was published with it.

### `trusted publishing`

```ts
[publishing] github = { repository = "org/repo", workflow = "release.yml" }
```

Publishing from a CI workflow through its OIDC identity, with no long-lived token.

The workflow that may publish a package is the one that `[publishing] github` names in the last version that a person published.
A version that comes from a workflow does not change it, so the first version of a package is always published by a person.

### `POST /api/v1/oidc/token`

```ts
POST /api/v1/oidc/token
```

The token exchange of RFC 8693, in a form: `grant_type=urn:ietf:params:oauth:grant-type:token-exchange`, `subject_token` with the
identity token of GitHub, whose audience is the address of the registry, `subject_token_type=urn:ietf:params:oauth:token-type:jwt`
and `resource` with the name of the package. It answers `access_token`, `issued_token_type`, `token_type` and `expires_in`, which is 900. The
token publishes that package and nothing else. An identity that is not the publisher of the package is a 400 with the `error`
`invalid_target`, and a wrong identity token one with `invalid_request`.

### `rt audit --provenance`

```ts
rt audit --provenance [--json]
```

Lists the packages of `rt.lock` that are not of this machine, first those without a verified provenance. It asks each registry again, and what `rt.lock` says and the registry did not sign is `dep::signature`. With `--json`, a list of `{ "name", "version", "provenance", "signer" }`. With `require_provenance = true` in `[dependencies.policy]`, a package of a registry or of git without it is `dep::provenance`.
