# Contract: `rt:auth`

Exports of `rt:auth` as functions and the namespaces `password`, `signedCookie`, `jwt`, `jwks`, `oauth`, `totp`.

### `session`

```ts
function session<S extends Serializable>(options: { secret: string | Bytes; cookie?: string; ttl?: Duration; rolling?: boolean; store?: "cookie" | RedisBackend | Database }): SessionManager<S>;
```

Sessions in a sealed cookie (default, up to 4 KiB) or in Redis or SQL with a random id in the cookie; cookies `Secure`, `HttpOnly`, `SameSite=Lax`, `__Host-` prefix; `secret` rotation with several keys.

### `SessionManager.prototype.read`

```ts
read(ctx: Ctx): Promise<S | null>;
```

The function of section 6.5 (`sesion.leer`).

### `SessionManager.prototype.write`

```ts
write(ctx: Ctx, data: S): Promise<void>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `SessionManager.prototype.destroy`

```ts
destroy(ctx: Ctx): Promise<void>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `SessionManager.prototype.regenerate`

```ts
regenerate(ctx: Ctx): Promise<void>;
```

New id after login (session fixation).

### `SessionManager.prototype.middleware`

```ts
middleware(): Middleware<object, { session: S | null }>;
```

Sets `ctx.state.session`.

### `auth`

```ts
function auth<U>(options: { session: SessionManager<{ userId: string }>; load: (id: string) => Promise<U | null> }): Middleware<object, { user: U | null }> & { require(ctx: Ctx): U };
```

Adds `ctx.auth.require()` of section 9.2 (401 without a session) and `ctx.state.user`.

### `password.hash`

```ts
function hash(password: string): Promise<string>;
```

Argon2id PHC string with the defaults of 046.

### `password.verify`

```ts
function verify(password: string, phc: string): Promise<boolean>;
```

Constant time; also verifies bcrypt and scrypt PHC strings for migrations.

### `password.needsRehash`

```ts
function needsRehash(phc: string): boolean;
```

Behaviour as described; errors carry the stable codes of this specification.

### `signedCookie.sign`

```ts
function sign(value: string, secret: string | Bytes): string;
```

HMAC-SHA256.

### `signedCookie.unsign`

```ts
function unsign(signed: string, secrets: (string | Bytes)[]): string | null;
```

Behaviour as described; errors carry the stable codes of this specification.

### `jwt.sign`

```ts
function sign<C extends object>(claims: C, key: JwtKey, options?: { expiresIn?: Duration; issuer?: string; audience?: string | string[]; subject?: string; kid?: string }): Promise<string>;
```

HS256, HS384, HS512, RS256, PS256, ES256, ES384, EdDSA.

### `jwt.verify`

```ts
function verify<C>(token: string, keys: JwtKey | JwtKey[] | JwksSource, options?: { issuer?: string; audience?: string; clockTolerance?: Duration; algorithms?: string[] }): Promise<C & JwtClaims>;
```

`alg: none` refused; the algorithm must match the key type; claims validated against `C` (048).

### `jwt.decode`

```ts
function decode(token: string): { header: object; payload: JsonValue };
```

No verification; for debugging.

### `jwks.remote`

```ts
function remote(url: string, options?: { cacheTtl?: Duration }): JwksSource;
```

Fetched with the HTTP client, cached per core, refreshed on unknown `kid`.

### `oauth.client`

```ts
function client(options: { provider: "google" | "github" | "microsoft" | "apple" | OidcDiscovery; clientId: string; clientSecret: string; redirectUri: string; scopes?: string[] }): OAuthClient;
```

OAuth 2.1 with PKCE (S256) and `state`; OIDC discovery and ID token verification.

### `OAuthClient.prototype.authorize`

```ts
authorize(ctx: Ctx, options?: { prompt?: string; loginHint?: string }): Response;
```

Redirect to the provider with PKCE and state stored in a sealed cookie.

### `OAuthClient.prototype.callback`

```ts
callback(ctx: Ctx): Promise<{ tokens: OAuthTokens; idToken?: IdTokenClaims; profile?: OAuthProfile }>;
```

Checks state and PKCE, exchanges the code, verifies the ID token.

### `OAuthClient.prototype.refresh`

```ts
refresh(refreshToken: string): Promise<OAuthTokens>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `totp.generate`

```ts
function generate(secret: Bytes, options?: { digits?: 6 | 8; period?: i32 }): string;
```

RFC 6238.

### `totp.verify`

```ts
function verify(secret: Bytes, code: string, options?: { window?: i32 }): boolean;
```

Behaviour as described; errors carry the stable codes of this specification.

### `totp.uri`

```ts
function uri(secret: Bytes, account: string, issuer: string): string;
```

`otpauth://` URI for QR codes.

### `passkey.registrationOptions`

```ts
function registrationOptions(ctx: Ctx, user: { id: Bytes; name: string; displayName: string }, options?: { residentKey?: "required" | "preferred" }): Promise<PublicKeyCredentialCreationOptionsJSON>;
```

Creates the `challenge` value (sealed in the session) and the options for `navigator.credentials.create`.

### `passkey.verifyRegistration`

```ts
function verifyRegistration(ctx: Ctx, response: RegistrationResponseJSON): Promise<StoredCredential>;
```

Checks origin, RP id hash, the `challenge` value, flags and attestation; returns the credential to store.

### `passkey.authenticationOptions`

```ts
function authenticationOptions(ctx: Ctx, options?: { allowCredentials?: Bytes[]; conditional?: boolean }): Promise<PublicKeyCredentialRequestOptionsJSON>;
```



### `passkey.verifyAuthentication`

```ts
function verifyAuthentication(ctx: Ctx, response: AuthenticationResponseJSON, credential: StoredCredential): Promise<{ newSignCount: u32 }>;
```

Checks the signature and the signature counter.

### `passkey.client`

```ts
function client(): { register(options: PublicKeyCredentialCreationOptionsJSON): Promise<RegistrationResponseJSON>; authenticate(options: PublicKeyCredentialRequestOptionsJSON): Promise<AuthenticationResponseJSON> };
```

Island helpers around `navigator.credentials` with base64url encoding.

### `magicLink.send`

```ts
function send(ctx: Ctx, email: Email, options: { mailer: Mailer; template: Component<{ url: string }>; redirectTo?: TypedHref }): Promise<void>;
```



### `magicLink.verify`

```ts
function verify(ctx: Ctx, token: string): Promise<{ email: Email } | null>;
```



### `policy`

```ts
function policy<U, R, A extends string>(rules: Record<A, (user: U, resource: R) => boolean | Promise<boolean>>): Policy<U, R, A>;
```

Typed rules; unknown actions are type errors.

### `can`

```ts
function can<U, R, A extends string>(p: Policy<U, R, A>, user: U | null, action: A, resource: R): Promise<boolean>;
```



### `authorize`

```ts
function authorize<U, R, A extends string>(p: Policy<U, R, A>, user: U | null, action: A, resource: R): Promise<void>;
```

Throws `unauthorized()` without a user and `forbidden()` when the rule refuses.
