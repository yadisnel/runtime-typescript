# Contract: `rt:auth`

Exports of `rt:auth` as functions and the namespaces `password`, `signedCookie`, `jwt`, `jwks`, `oauth`, `totp`.

### `session`

```ts
function session<S extends Serializable>(options?: { secret?: string | Bytes | (string | Bytes)[]; cookie?: string; ttl?: Duration; rolling?: boolean; store?: "cookie" | RedisBackend | Database }): SessionManager<S>;
```

Sessions in a sealed cookie (default) or in Redis or SQL with a random id in the cookie, which is sealed too. The cookie is
`__Host-session` by default, `Secure`, `HttpOnly` and `SameSite=Lax`, and it ends with the session. `ttl` is 7 days by default.
With `rolling`, a session read in the second half of its time lasts `ttl` more.

`secret` may be a list, for a rotation: the first one seals, all of them open, and a session of an old one is sealed again with
the first when it is read. `ERR_CRYPTO_KEY` for an empty list or an empty secret. Without `secret` it is the variable
`RT_SECRET` of the environment, which every replica needs. A program without it uses a random one until it ends, the same
in all its cores.

A session that does not fit in the 4096 bytes that browsers keep of a cookie is `ERR_SESSION_TOO_LARGE`. One in a cookie is good
until it ends in any browser that has a copy, also after `destroy` and `regenerate`, which only a store can end.

A client of `rt:redis` keeps each session under `rt:session:<name>` with its time. A database has them in the table
`rt_records`, which `rt:auth` makes, and those that ended leave it within a minute of the next one that is written. The
name of a record is a hash of the id, so that who reads the store cannot use its sessions. A program with another kind of store
gives an object of `SessionStore`, with `load`, `save`, `renew` and `remove`. `renew` changes a record and says whether it was
there, so that a request which had read a session does not bring it back after another one has ended it.

### `SessionManager.prototype.read`

```ts
read(ctx: Ctx): Promise<S | null>;
```

The session of the request. It is `null` without a cookie, for one that no secret opens, for a session that ended, and for one
whose data is not of the type `S`, as after a deployment that changed it.

### `SessionManager.prototype.write`

```ts
write(ctx: Ctx, data: S): Promise<void>;
```

Puts `data` in the session of the request, or in a new one, which lasts `ttl` from now.

### `SessionManager.prototype.destroy`

```ts
destroy(ctx: Ctx): Promise<void>;
```

Deletes the cookie, and the session from its store.

### `SessionManager.prototype.regenerate`

```ts
regenerate(ctx: Ctx): Promise<void>;
```

Gives the session another id and takes the old one out of the store. A program calls it after a sign-in, so that an id that
somebody knew from before is of no use (session fixation).

### `SessionManager.prototype.middleware`

```ts
middleware(): Middleware<object, { session: S | null }>;
```

Sets `ctx.state.session`.

### `auth`

```ts
function auth<U>(options: { session: SessionManager<{ userId: string }>; load: (id: string) => Promise<U | null> }): Middleware<object, { user: U | null }> & { require(ctx: Ctx): U };
```

Sets `ctx.state.user`: the one that `load` gives for the session, and `null` without a session or when `load` gives none. `require` gives the same user, and without one, or in a request that did not go through this middleware, it throws an `HttpError` with the status 401.

### `password.hash`

```ts
function hash(password: string): Promise<string>;
```

Argon2id PHC string with the defaults.

### `password.verify`

```ts
function verify(password: string, phc: string): Promise<boolean>;
```

Constant time. It also verifies the hashes of other systems, for migrations: Argon2id with other parameters, bcrypt (`$2a$`,
`$2b$` and `$2y$`) and scrypt in the PHC format. `ERR_CRYPTO_INPUT` for a text that is none of them, and for one that asks for
more memory than the core has.

### `password.needsRehash`

```ts
function needsRehash(phc: string): boolean;
```

Whether `phc` is not an Argon2id hash with the parameters of `password.hash`, so the next sign-in stores a new one.

### `signedCookie.sign`

```ts
function sign(value: string, secret: string | Bytes): string;
```

`value`, a point and its HMAC-SHA256 in base64url without padding. `ERR_CRYPTO_KEY` for an empty secret.

### `signedCookie.unsign`

```ts
function unsign(signed: string, secrets: (string | Bytes)[]): string | null;
```

The value when one of the `secrets` signed it, and `null` otherwise. The secrets of a rotation go in one list, in any order.

### `jwt.sign`

```ts
function sign<C extends object>(claims: C, key: JwtKey, options?: { algorithm?: JwtAlgorithm; expiresIn?: Duration; issuer?: string; audience?: string | string[]; subject?: string; kid?: string }): Promise<string>;
```

```ts
type JwtKey = string | Bytes | { readonly pem: string; readonly kid?: string };
type JwtAlgorithm = "HS256" | "HS384" | "HS512" | "RS256" | "PS256" | "ES256" | "ES384" | "EdDSA";
```

A text or `Bytes` is the secret of HS256, HS384 and HS512; a private key in PEM (PKCS #8, or PKCS #1 and SEC 1) is one of
RSA, P-256, P-384 or Ed25519. Without `algorithm`, a secret signs with HS256, RSA with RS256, and the others with the only
one each has. The header is `alg`, `kid` when there is one (that of the options before that of the key) and `typ`. `iat` is
the time of the signature unless the claims have it, `exp` is `iat` plus `expiresIn`, and `iss`, `aud` and `sub` come from
the options, which win over the claims.

`ERR_JWT_ALGORITHM` when the key does not sign with `algorithm`. `ERR_CRYPTO_KEY` for an empty secret, for a secret that is
a PEM text (a public key taken for a secret is an attack; a PEM key goes in `{ pem }`) and for a PEM key of another kind.

### `jwt.verify`

```ts
function verify<C>(token: string, keys: JwtKey | JwtKey[] | JwksSource, options?: { issuer?: string; audience?: string; clockTolerance?: Duration; algorithms?: string[] }): Promise<C & JwtClaims>;
```

Tries the keys that the algorithm of the token can have, and those of its `kid` alone when both have one. `algorithms`
narrows the ones accepted. The checks are made in this order, and the first that fails gives the error, a `JwtError`:

- `ERR_JWT_MALFORMED`: not three parts in base64url without padding, or a header or claims that are not a JSON object.
- `ERR_JWT_ALGORITHM`: `none`, an algorithm that is not of the list or not accepted, one that no key has, or a header with
  `crit`, which names extensions that `rt:auth` does not have.
- `ERR_JWT_SIGNATURE`: no key made the signature.
- `ERR_JWT_EXPIRED`: `exp` is not after the time, less `clockTolerance` (0 by default).
- `ERR_JWT_NOT_YET_VALID`: `nbf` is after the time, plus `clockTolerance`.
- `ERR_JWT_CLAIM`: `exp`, `nbf` or `iat` that is not a number, `aud` that is neither a text nor texts, no `aud` equal to
  `audience`, or an `iss` that is not `issuer`.

Then the claims are validated against `C`, which throws its `ValidationError`. A token without `exp` does not expire:
`C` says whether it is asked for.

### `jwt.decode`

```ts
function decode(token: string): { header: object; payload: object };
```

No verification; for debugging. `ERR_JWT_MALFORMED` for what is no token.

### `jwks.remote`

```ts
function remote(url: string, options?: { cacheTtl?: Duration }): JwksSource;
```

Fetched with the HTTP client, which follows no redirect here, and cached per core for `cacheTtl`, an hour by default. A token with a `kid` that the set does not have brings the set
again, at most once every 30 seconds. When the set cannot be had, the keys from before are good until twice `cacheTtl`, and then
it is `ERR_JWKS_UNAVAILABLE`. Keys for encryption, of algorithms that `jwt.verify` does not have and of RSA
with less than 2048 bits are left out.

### `oauth.client`

```ts
function client(options: { provider: "google" | "github" | "microsoft" | "apple" | OidcDiscovery; clientId: string; clientSecret: string; redirectUri: string; scopes?: string[] }): OAuthClient;
```

OAuth 2.1 with PKCE (S256) and `state`; OIDC discovery and ID token verification. The errors are `OAuthError`, with the `error` of
the provider in `reason`:

- `ERR_OAUTH_STATE`: the sign-in did not start in this browser in the last 10 minutes, was used already, or the answer is of
  another provider (RFC 9207).
- `ERR_OAUTH_DENIED`: the person or the provider did not give access.
- `ERR_OAUTH_PROVIDER`: the provider refused a request, its answer is not what the specification says, or its issuer or one
  of its endpoints is not an address of HTTPS. In this machine they may be of HTTP.
- `ERR_OAUTH_ID_TOKEN`: no ID token, one that is not of this sign-in, or one with an empty `sub`. One that is not signed, or
  that expired, is a `JwtError`.

### `OAuthClient.prototype.authorize`

```ts
authorize(ctx: Ctx, options?: { prompt?: string; loginHint?: string }): Promise<Response>;
```

Redirect to the provider with PKCE and `state`, both stored in the sealed cookie `__Host-oauth`. The first one of an
`OidcDiscovery` reads the discovery document.

### `OAuthClient.prototype.callback`

```ts
callback(ctx: Ctx): Promise<{ tokens: OAuthTokens; idToken?: IdTokenClaims; profile?: OAuthProfile }>;
```

Checks `state` and the provider, exchanges the code with the PKCE verifier, and verifies the ID token: its signature with the keys
of the issuer, `iss`, `aud`, `azp`, `exp` and `nonce`. GitHub, which gives no ID token, has a `profile`.

### `OAuthClient.prototype.refresh`

```ts
refresh(refreshToken: string): Promise<OAuthTokens>;
```

New tokens. A provider that gives another refresh token with them does not take the old one again.

### `totp.generate`

```ts
function generate(secret: Bytes, options?: { digits?: 6 | 8; period?: i32 }): string;
```

The code of now (RFC 6238, with HMAC-SHA1 as authenticator apps have it), of 6 digits for each 30 seconds by default.
`ERR_CRYPTO_KEY` for an empty secret and `ERR_CRYPTO_INPUT` for a period under 1.

### `totp.verify`

```ts
function verify(secret: Bytes, code: string, options?: { window?: i32 }): boolean;
```

Whether `code`, of 6 or 8 digits, is the one of this period of 30 seconds or of the `window` ones before and after it: 1 by
default and at most 10 (`ERR_CRYPTO_INPUT`). A code is good again while it lasts: who asks for one use only keeps the last.

### `totp.uri`

```ts
function uri(secret: Bytes, account: string, issuer: string): string;
```

`otpauth://` URI for QR codes.

### `passkey.server`

```ts
function server(options: PasskeyServerOptions): Passkeys;
```

The passkeys of a site. A program makes it in a constant of a module, so what is wrong in the options stops the program when it
starts:

```ts
export const passkeys = passkey.server({ origin: env.require("ORIGIN"), session: sessions, store: database() });
```

`PasskeyServerOptions` has `origin` and `session`, the manager of the sessions, and may have `rpId`, `name` and `store`, which
is a `RedisBackend` or a `Database`.

`origin` is where browsers find the program, such as `https://shop.example`, and comes from its settings. The host of a request is
never used, because who sends the request writes it. `rpId` is the domain that the passkeys belong to: the host of `origin`, or a
domain that it is in, which its other hosts then share. The passkeys of a domain do not work in another one. `name` is what the
browser shows, and is `rpId` by default. `PasskeyError` `ERR_PASSKEY_ORIGIN` is the error of an `origin` that is empty, that has
a path, a user or an IP address, or that is not of HTTPS outside of `localhost`, and of an `rpId` that `origin` is not in.

Each question to a browser has a `challenge` value that is good for one answer, right or wrong. It belongs to the browser that
asked, which has a random value in the cookie `__Host-passkey`, and to its session in `session`: the answer is refused after the
session ends, after `regenerate`, and in another session. Who has no session yet, as in a sign-in, answers without one. A session
has one question at a time, and a new one takes the place of the one before.

`store` is where the questions wait. By default it is the memory of the process, which all its cores share, with room for
100,000 questions. Replicas need a server that they share, of `rt:redis` or `rt:sql`: without one, an answer that gets to a process that did
not ask is refused with `ERR_PASSKEY_STORE`, and so is one that comes after the process starts again.

### `Passkeys.prototype.registrationOptions`

```ts
registrationOptions(ctx: Ctx, user: { id: Bytes; name: string; displayName: string }, options?: { residentKey?: "required" | "preferred"; userVerification?: "required" | "preferred" }): Promise<PublicKeyCredentialCreationOptionsJSON>;
```

Asks for a new passkey, for 5 minutes, and gives the options for `navigator.credentials.create`. It asks for ES256, EdDSA
and RS256 keys, and for no attestation. `userVerification` is `required` by default, and so is `residentKey`, without which the person has to give
a name to sign in. The id of a user has from 1 to 64 bytes (`RangeError`), and says nothing of the person.

A program lets somebody add a passkey only when they have just signed in or shown another factor. Otherwise who takes a session
adds a passkey of their own, and keeps the account after the session ends.

### `Passkeys.prototype.verifyRegistration`

```ts
verifyRegistration(ctx: Ctx, response: RegistrationResponseJSON): Promise<StoredCredential>;
```

Checks origin, RP id hash, the `challenge` value, flags and attestation; returns the credential to store, with its key in PEM. The
errors are `PasskeyError`:

- `ERR_PASSKEY_RESPONSE`: an answer that is cut or not well formed, of an algorithm or a format of attestation that `passkey` does
  not have, or of another credential.
- `ERR_PASSKEY_CEREMONY`: an answer that nobody waits for, because it is late, is a second one, or comes from another browser or
  session; one with another `challenge`, origin or site; one of a page in a frame of another origin; or one of a person that the
  authenticator did not verify.
- `ERR_PASSKEY_STORE`: an answer to a question that is in the memory of another process.
- `ERR_PASSKEY_SIGNATURE`: a signature that is not of the key.
- `ERR_PASSKEY_COUNTER`: a passkey that may have been copied.

A `packed` attestation is checked with its certificate, or with the key of the credential when it has none. Nobody says which
authorities are good, so it does not prove the model of the authenticator, whose number is in `aaguid`.

### `Passkeys.prototype.authenticationOptions`

```ts
authenticationOptions(ctx: Ctx, options?: { allowCredentials?: Bytes[]; conditional?: boolean; userVerification?: "required" | "preferred" }): Promise<PublicKeyCredentialRequestOptionsJSON>;
```

The options for `navigator.credentials.get`. Without `allowCredentials` the person chooses one of the passkeys of the site.
With `conditional` they have `mediation: "conditional"`, and the browser shows the passkeys in a field of the page with
`autocomplete="webauthn"`. That page may be open for a while, so its `challenge` waits for an hour.

### `Passkeys.prototype.verifyAuthentication`

```ts
verifyAuthentication(ctx: Ctx, response: AuthenticationResponseJSON, credential: StoredCredential | undefined): Promise<{ newSignCount: u32; isBackedUp: boolean }>;
```

`credential` is the one with the `rawId` of the answer, or `undefined` when the program has none, which is
`ERR_PASSKEY_RESPONSE` and spends the question too.

Checks the signature and the signature counter, with the errors of `verifyRegistration`. A counter that does not go on is
`ERR_PASSKEY_COUNTER`, except when it is always 0, as in the authenticators that do not count.

### `passkey.client`

```ts
function client(): { register(options: PublicKeyCredentialCreationOptionsJSON): Promise<RegistrationResponseJSON>; authenticate(options: PublicKeyCredentialRequestOptionsJSON): Promise<AuthenticationResponseJSON> };
```

Island helpers around `navigator.credentials` with base64url encoding. `rt:auth` exports the types of the options and
of the answers. The global ones with those names are those of the DOM, which let more members be missing.

An island calls them when the person asks for it, with the options that a server function gave, and sends the answer to
another one. A second ceremony ends the first with `AbortError`, so a button works while a field offers the passkeys. What
the browser says comes as it is: `NotAllowedError` when the person says no or the time ends, and `InvalidStateError` for a
device that has a passkey of that person. The `code` is `ERR_PASSKEY_BROWSER` in a browser without passkeys, in a page that
is not of HTTPS nor of `localhost`, and on the server, which renders the island and has none. `passkey.server`
runs on the server: an island that uses it is `ui::not-in-browser`.

### `magicLink.send`

```ts
function send(ctx: Ctx, email: Email, options: { mailer: Mailer; from: string; subject: string; template: Component<{ url: string }>; url: string; redirectTo?: string; store?: RedisBackend | Database }): Promise<void>;
```

Sends a link that is good for 15 minutes. The cookie `__Host-magic-link` ties it to the browser, and the last link that a browser
asks for is the one that works.

`url` is the whole URL of the page that calls `magicLink.verify`, which gets the token in its parameter `token`. The program
writes it because the host of a request is what its client says: a link made from it could take the token to another site.
`redirectTo` is a path of that site for after the sign-in, and `verify` gives it back. One of another site is a `TypeError`,
and so is one that starts with `//` once its dots are resolved, as `/.//evil.example`, which a redirect takes for a host.

An `email` that is not one address alone is a `ValidationError`. `send` does not know which addresses have an
account, so it does the same for all of them. A program that looks for the account does it after `verify`, because an
answer that changes before the email says who has one. Nothing is sent when `send` throws one of these two errors.

The links wait in the memory of the process, whose cores share them, until it ends. A program with several replicas gives
both functions the same `store`.

### `magicLink.verify`

```ts
function verify(ctx: Ctx, token: string, options?: { store?: RedisBackend | Database }): Promise<{ email: Email; redirectTo?: string } | null>;
```

The address of the link; `null` for a link that was used, that is old or of another browser. Opening it in another browser, as
some mail programs do to look at it, does not use it up.

### `policy`

```ts
function policy<U, R, A extends string>(rules: Record<A, (user: U, resource: R) => boolean | Promise<boolean>>): Policy<U, R, A>;
```

Typed rules; unknown actions are type errors.

### `can`

```ts
function can<U, R, A extends string>(p: Policy<U, R, A>, user: U | null, action: A, resource: R): Promise<boolean>;
```

Whether the rule of `action` lets `user` do it. It is `false` without a user, and what a rule throws goes on.

### `authorize`

```ts
function authorize<U, R, A extends string>(p: Policy<U, R, A>, user: U | null, action: A, resource: R): Promise<void>;
```

Throws `unauthorized()` without a user and `forbidden()` when the rule refuses: an `HttpError` 401 or 403.
