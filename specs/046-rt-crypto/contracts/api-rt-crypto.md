# Contract: `rt:crypto`

Exports of `rt:crypto` as namespaces `hash`, `hmac`, `aead`, `sign`, `kdf`, `x25519`, `random`, `keys` and functions.

### `hash.sha256`

```ts
function sha256(data: Bytes | Uint8Array | string): Bytes;
```

Synchronous: hashing runs on the core (it is fast and bounded by the input size); inputs over 1 MiB go through `hash.stream`.

### `hash.sha384`

```ts
function sha384(data: Bytes | Uint8Array | string): Bytes;
```

Behaviour as described; errors carry the stable codes of this specification.

### `hash.sha512`

```ts
function sha512(data: Bytes | Uint8Array | string): Bytes;
```

Behaviour as described; errors carry the stable codes of this specification.

### `hash.blake3`

```ts
function blake3(data: Bytes | Uint8Array | string, options?: { key?: Bytes; length?: i32 }): Bytes;
```

Keyed mode with a 32-byte key.

### `hash.stream`

```ts
function stream(algorithm: "sha256" | "sha384" | "sha512" | "blake3"): Hasher;
```

Incremental: `update(data)`, `digest()`.

### `hmac.sign`

```ts
function sign(algorithm: "sha256" | "sha384" | "sha512", key: Bytes, data: Bytes | Uint8Array | string): Bytes;
```

Behaviour as described; errors carry the stable codes of this specification.

### `hmac.verify`

```ts
function verify(algorithm: "sha256" | "sha384" | "sha512", key: Bytes, data: Bytes | Uint8Array | string, mac: Bytes): boolean;
```

Constant-time comparison.

### `aead.encrypt`

```ts
function encrypt(algorithm: "aes-256-gcm" | "aes-128-gcm" | "chacha20-poly1305" | "xchacha20-poly1305", key: Bytes, plaintext: Bytes | Uint8Array | string, options?: { nonce?: Bytes; aad?: Bytes }): { nonce: Bytes; ciphertext: Bytes };
```

A random nonce by default; supplying a nonce is allowed only for protocols that need it.

### `aead.decrypt`

```ts
function decrypt(algorithm: "aes-256-gcm" | "aes-128-gcm" | "chacha20-poly1305" | "xchacha20-poly1305", key: Bytes, nonce: Bytes, ciphertext: Bytes, aad?: Bytes): Bytes;
```

`CryptoError` `ERR_CRYPTO_AUTH` on a tag mismatch.

### `aead.seal`

```ts
function seal(key: Bytes, plaintext: Bytes | string, aad?: Bytes): string;
```

XChaCha20-Poly1305 with a random nonce, output as `v1.<base64url nonce><base64url ciphertext>`; the easy form for tokens and cookies.

### `aead.open`

```ts
function open(key: Bytes, sealed: string, aad?: Bytes): Bytes;
```

Behaviour as described; errors carry the stable codes of this specification.

### `sign.ed25519.generate`

```ts
function generate(): { publicKey: Bytes; secretKey: Bytes };
```

Behaviour as described; errors carry the stable codes of this specification.

### `sign.ed25519.sign`

```ts
function sign(secretKey: Bytes, message: Bytes | string): Bytes;
```

Behaviour as described; errors carry the stable codes of this specification.

### `sign.ed25519.verify`

```ts
function verify(publicKey: Bytes, message: Bytes | string, signature: Bytes): boolean;
```

Behaviour as described; errors carry the stable codes of this specification.

### `sign.ecdsa.sign`

```ts
function sign(curve: "p256" | "p384", privateKeyPem: string, message: Bytes | string): Bytes;
```

DER signatures.

### `sign.ecdsa.verify`

```ts
function verify(curve: "p256" | "p384", publicKeyPem: string, message: Bytes | string, signature: Bytes): boolean;
```

Behaviour as described; errors carry the stable codes of this specification.

### `sign.rsa.sign`

```ts
function sign(scheme: "pkcs1-sha256" | "pss-sha256", privateKeyPem: string, message: Bytes | string): Bytes;
```

Behaviour as described; errors carry the stable codes of this specification.

### `sign.rsa.verify`

```ts
function verify(scheme: "pkcs1-sha256" | "pss-sha256", publicKeyPem: string, message: Bytes | string, signature: Bytes): boolean;
```

Behaviour as described; errors carry the stable codes of this specification.

### `kdf.hkdf`

```ts
function hkdf(hash: "sha256" | "sha512", ikm: Bytes, salt: Bytes, info: Bytes | string, length: i32): Bytes;
```

Behaviour as described; errors carry the stable codes of this specification.

### `kdf.pbkdf2`

```ts
function pbkdf2(hash: "sha256" | "sha512", password: string | Bytes, salt: Bytes, iterations: i32, length: i32): Promise<Bytes>;
```

Runs on the blocking pool.

### `kdf.argon2id`

```ts
function argon2id(password: string | Bytes, salt: Bytes, options?: { memoryKiB?: i32; iterations?: i32; parallelism?: i32; length?: i32 }): Promise<Bytes>;
```

Runs on the blocking pool; defaults from RFC 9106's second recommended option (64 MiB, 3 passes, 4 lanes).

### `x25519.generate`

```ts
function generate(): { publicKey: Bytes; secretKey: Bytes };
```

Behaviour as described; errors carry the stable codes of this specification.

### `x25519.agree`

```ts
function agree(secretKey: Bytes, peerPublicKey: Bytes): Bytes;
```

Behaviour as described; errors carry the stable codes of this specification.

### `random.bytes`

```ts
function bytes(n: i32): Bytes;
```

`getrandom(2)` with a per-core buffer.

### `random.int`

```ts
function int(min: i64, max: i64): i64;
```

Uniform without modulo bias.

### `random.token`

```ts
function token(bytes?: i32): string;
```

Base64url, 32 bytes by default.

### `random.uuid`

```ts
function uuid(version?: 4 | 7): string;
```

UUID v7 is time-ordered.

### `constantTimeEqual`

```ts
function constantTimeEqual(a: Bytes | string, b: Bytes | string): boolean;
```

Behaviour as described; errors carry the stable codes of this specification.

### `keys.parsePem`

```ts
function parsePem(pem: string): { type: string; der: Bytes }[];
```

Behaviour as described; errors carry the stable codes of this specification.

### `keys.generateEcdsa`

```ts
function generateEcdsa(curve: "p256" | "p384"): { privateKeyPem: string; publicKeyPem: string };
```

Behaviour as described; errors carry the stable codes of this specification.

### `keys.generateRsa`

```ts
function generateRsa(bits: 2048 | 3072 | 4096): Promise<{ privateKeyPem: string; publicKeyPem: string }>;
```

Blocking pool.

### `CryptoError`

```ts
class CryptoError extends Error { code: string }
```

`ERR_CRYPTO_AUTH`, `ERR_CRYPTO_KEY`, `ERR_CRYPTO_INPUT`.
