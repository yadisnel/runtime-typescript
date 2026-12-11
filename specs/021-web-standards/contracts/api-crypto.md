# Contract: Web Crypto

`crypto` and `crypto.subtle`.

### `crypto.getRandomValues`

```ts
getRandomValues<T extends ArrayBufferView>(array: T): T;
```

From `getrandom(2)`, buffered per core.

### `crypto.randomUUID`

```ts
randomUUID(): string;
```

Version 4 UUID.

### `crypto.subtle`

```ts
readonly subtle: SubtleCrypto;
```

Algorithms through `rt-crypto` (D-049): SHA-1, SHA-256, SHA-384, SHA-512, HMAC, AES-GCM, AES-CBC, AES-CTR, AES-KW, ECDSA P-256 and P-384, ECDH, Ed25519, X25519, RSASSA-PKCS1-v1_5, RSA-PSS, RSA-OAEP, HKDF, PBKDF2.

### `SubtleCrypto.prototype.digest`

```ts
digest(algorithm: AlgorithmIdentifier, data: BufferSource): Promise<ArrayBuffer>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `SubtleCrypto.prototype.importKey`

```ts
importKey(format: KeyFormat, keyData: BufferSource | JsonWebKey, algorithm: AlgorithmIdentifier, extractable: boolean, usages: KeyUsage[]): Promise<CryptoKey>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `SubtleCrypto.prototype.exportKey`

```ts
exportKey(format: KeyFormat, key: CryptoKey): Promise<ArrayBuffer | JsonWebKey>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `SubtleCrypto.prototype.generateKey`

```ts
generateKey(algorithm: AlgorithmIdentifier, extractable: boolean, usages: KeyUsage[]): Promise<CryptoKey | CryptoKeyPair>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `SubtleCrypto.prototype.sign`

```ts
sign(algorithm: AlgorithmIdentifier, key: CryptoKey, data: BufferSource): Promise<ArrayBuffer>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `SubtleCrypto.prototype.verify`

```ts
verify(algorithm: AlgorithmIdentifier, key: CryptoKey, signature: BufferSource, data: BufferSource): Promise<boolean>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `SubtleCrypto.prototype.encrypt`

```ts
encrypt(algorithm: AlgorithmIdentifier, key: CryptoKey, data: BufferSource): Promise<ArrayBuffer>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `SubtleCrypto.prototype.decrypt`

```ts
decrypt(algorithm: AlgorithmIdentifier, key: CryptoKey, data: BufferSource): Promise<ArrayBuffer>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `SubtleCrypto.prototype.deriveBits`

```ts
deriveBits(algorithm: AlgorithmIdentifier, baseKey: CryptoKey, length?: i32): Promise<ArrayBuffer>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `SubtleCrypto.prototype.deriveKey`

```ts
deriveKey(algorithm: AlgorithmIdentifier, baseKey: CryptoKey, derived: AlgorithmIdentifier, extractable: boolean, usages: KeyUsage[]): Promise<CryptoKey>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `SubtleCrypto.prototype.wrapKey`

```ts
wrapKey(format: KeyFormat, key: CryptoKey, wrappingKey: CryptoKey, algorithm: AlgorithmIdentifier): Promise<ArrayBuffer>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `SubtleCrypto.prototype.unwrapKey`

```ts
unwrapKey(format: KeyFormat, wrapped: BufferSource, unwrappingKey: CryptoKey, unwrapAlgorithm: AlgorithmIdentifier, unwrappedAlgorithm: AlgorithmIdentifier, extractable: boolean, usages: KeyUsage[]): Promise<CryptoKey>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `CryptoKey.prototype.type`

```ts
readonly type: "secret" | "private" | "public";
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `CryptoKey.prototype.algorithm`

```ts
readonly algorithm: KeyAlgorithm;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `CryptoKey.prototype.extractable`

```ts
readonly extractable: boolean;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `CryptoKey.prototype.usages`

```ts
readonly usages: KeyUsage[];
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.
