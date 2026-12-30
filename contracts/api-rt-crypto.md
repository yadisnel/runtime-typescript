# Contract: `rt:crypto`

Exports of `rt:crypto` as namespaces `hash`, `hmac`, `aead`, `sign`, `kdf`, `x25519`, `random`, `keys` and functions.

The memory of a `Bytes` given as a key or a password, and that of one with a key, a shared secret, random bytes or a PEM
block that a function gives, is overwritten with zeros when it is freed. A copy that the program makes and a string are not:
a private key in PEM stays in memory until something else is written there.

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

`key` has 32 bytes (keyed mode). `length` is 32 by default and at most 1 MiB.

### `hash.stream`

```ts
function stream(algorithm: "sha256" | "sha384" | "sha512" | "blake3"): Hasher;
```

Incremental: `update(data)`, `digest()`. After a `digest()` more data can come, and the next one is of all of it.

### `hmac.sign`

```ts
function sign(algorithm: "sha256" | "sha384" | "sha512", key: Bytes, data: Bytes | Uint8Array | string): Bytes;
```

Behaviour as described; errors carry the stable codes of this specification.

### `hmac.verify`

```ts
function verify(algorithm: "sha256" | "sha384" | "sha512", key: Bytes, data: Bytes | Uint8Array | string, mac: Bytes): boolean;
```

Constant-time comparison with the whole HMAC: a shorter `mac` is `false`.

### `aead.encrypt`

```ts
function encrypt(algorithm: "aes-256-gcm" | "aes-128-gcm" | "chacha20-poly1305" | "xchacha20-poly1305", key: Bytes, plaintext: Bytes | Uint8Array | string, options?: { nonce?: Bytes; aad?: Bytes }): { nonce: Bytes; ciphertext: Bytes };
```

A random nonce by default; supplying a nonce is allowed only for protocols that need it. The ciphertext ends with the tag
of 16 bytes. The key has 16 bytes for AES-128 and 32 for the others. The nonce has 12 bytes, or 24 for
XChaCha20-Poly1305; AES-GCM also takes one of up to 128 bytes.

### `aead.decrypt`

```ts
function decrypt(algorithm: "aes-256-gcm" | "aes-128-gcm" | "chacha20-poly1305" | "xchacha20-poly1305", key: Bytes, nonce: Bytes, ciphertext: Bytes, aad?: Bytes): Bytes;
```

`CryptoError` `ERR_CRYPTO_AUTH` on a tag mismatch, also for a ciphertext shorter than a tag.

### `aead.seal`

```ts
function seal(key: Bytes, plaintext: Bytes | string, aad?: Bytes): string;
```

XChaCha20-Poly1305 with a random nonce, output as `v1.<base64url nonce><base64url ciphertext>`; the easy form for tokens and cookies.

### `aead.open`

```ts
function open(key: Bytes, sealed: string, aad?: Bytes): Bytes;
```

The bytes given to `seal`. `ERR_CRYPTO_AUTH` for any other text, which includes padding, spaces and a last character with
bits that say nothing.

### `sign.ed25519.generate`

```ts
function generate(): { publicKey: Bytes; secretKey: Bytes };
```

Both keys have 32 bytes. The secret one is the seed of RFC 8032.

### `sign.ed25519.sign`

```ts
function sign(secretKey: Bytes, message: Bytes | string): Bytes;
```

The 64 bytes of RFC 8032, always the same for the same message. `ERR_CRYPTO_KEY` for a key of another length.

### `sign.ed25519.verify`

```ts
function verify(publicKey: Bytes, message: Bytes | string, signature: Bytes): boolean;
```

`false` for a signature that does not verify. `ERR_CRYPTO_KEY` for a key of another length. A public key of small or mixed
order verifies as RFC 8032 says and as Node does, so whoever takes the key of someone else only knows that the signature is
of that key.

### `sign.ecdsa.sign`

```ts
function sign(curve: "p256" | "p384", privateKeyPem: string, message: Bytes | string): Bytes;
```

DER signatures, with SHA-256 for P-256 and SHA-384 for P-384, always the same for the same message (RFC 6979). The key is
PKCS #8 or SEC 1 without a password. `ERR_CRYPTO_KEY` for a key of another curve or algorithm.

### `sign.ecdsa.verify`

```ts
function verify(curve: "p256" | "p384", publicKeyPem: string, message: Bytes | string, signature: Bytes): boolean;
```

`false` for a signature that does not verify or that is not DER. The key is a `PUBLIC KEY` block, and `ERR_CRYPTO_KEY` one
of another curve or algorithm.

### `sign.rsa.sign`

```ts
function sign(scheme: "pkcs1-sha256" | "pss-sha256", privateKeyPem: string, message: Bytes | string): Bytes;
```

The salt of `pss-sha256` is random and has 32 bytes. `ERR_CRYPTO_KEY` for a key under 2048 bits or of another algorithm.

### `sign.rsa.verify`

```ts
function verify(scheme: "pkcs1-sha256" | "pss-sha256", publicKeyPem: string, message: Bytes | string, signature: Bytes): boolean;
```

`false` for a signature that does not verify, which includes a PSS salt of another length than 32 bytes. `ERR_CRYPTO_KEY`
for a key under 2048 bits or of another algorithm.

### `kdf.hkdf`

```ts
function hkdf(hash: "sha256" | "sha512", ikm: Bytes, salt: Bytes, info: Bytes | string, length: i32): Bytes;
```

RFC 5869. `ERR_CRYPTO_INPUT` for a length under 1 byte or over 255 hashes.

### `kdf.pbkdf2`

```ts
function pbkdf2(hash: "sha256" | "sha512", password: string | Bytes, salt: Bytes, iterations: i32, length: i32): Promise<Bytes>;
```

Runs on the blocking pool. `ERR_CRYPTO_INPUT` for fewer than 1 iteration, or a length outside 1 byte to 1 MiB.

### `kdf.argon2id`

```ts
function argon2id(password: string | Bytes, salt: Bytes, options?: { memoryKiB?: i32; iterations?: i32; parallelism?: i32; length?: i32 }): Promise<Bytes>;
```

Runs on the blocking pool; defaults from RFC 9106's second recommended option (64 MiB, 3 passes, 4 lanes) and 32 bytes of
output. `ERR_CRYPTO_INPUT` for a salt under 8 bytes, a length outside 4 bytes to 1 MiB, less than 8 KiB for each lane, or
more memory than the core has.

### `x25519.generate`

```ts
function generate(): { publicKey: Bytes; secretKey: Bytes };
```

Both keys have 32 bytes.

### `x25519.agree`

```ts
function agree(secretKey: Bytes, peerPublicKey: Bytes): Bytes;
```

The shared secret of RFC 7748, which goes through `kdf.hkdf` before it is a key. `ERR_CRYPTO_KEY` for a key of another
length, and for a public key that gives zero with every secret one.

### `random.bytes`

```ts
function bytes(n: i32): Bytes;
```

`getrandom(2)` with a per-core buffer. At most 64 MiB at once.

### `random.int`

```ts
function int(min: i64, max: i64): i64;
```

A number from `min` to the one before `max`, uniform without modulo bias. `ERR_CRYPTO_INPUT` when `max` is not over `min`.

### `random.token`

```ts
function token(bytes?: i32): string;
```

Base64url, 32 bytes by default. `ERR_CRYPTO_INPUT` for fewer than 1.

### `random.uuid`

```ts
function uuid(version?: 4 | 7): string;
```

UUID v7 is time-ordered: those of a core go up, also within a millisecond and when the clock goes back.

### `constantTimeEqual`

```ts
function constantTimeEqual(a: Bytes | string, b: Bytes | string): boolean;
```

The time depends on the lengths only. A string counts as its UTF-8 bytes.

### `keys.parsePem`

```ts
function parsePem(pem: string): { type: string; der: Bytes }[];
```

The blocks in order, with `type` the text after `BEGIN`. The text outside them does not count, so a text without blocks
gives an empty array. `ERR_CRYPTO_KEY` for a block without its end or without contents, or with other characters than
base64.

### `keys.generateEcdsa`

```ts
function generateEcdsa(curve: "p256" | "p384"): { privateKeyPem: string; publicKeyPem: string };
```

The private key in PKCS #8 and the public one as a `PUBLIC KEY` block.

### `keys.generateRsa`

```ts
function generateRsa(bits: 2048 | 3072 | 4096): Promise<{ privateKeyPem: string; publicKeyPem: string }>;
```

Blocking pool. The forms of `keys.generateEcdsa`, with the public exponent 65537 and primes chosen as FIPS 186-5 says.

### `CryptoError`

```ts
class CryptoError extends Error { code: string }
```

`ERR_CRYPTO_AUTH`, `ERR_CRYPTO_KEY`, `ERR_CRYPTO_INPUT`, `ERR_CRYPTO_RANDOM`.
