# Contract: Web Crypto

`crypto` and `crypto.subtle`.

### `crypto.getRandomValues`

```ts
getRandomValues<T extends Exclude<BufferSource, ArrayBuffer>>(array: T): T;
```

From `getrandom(2)`, buffered per core.

### `crypto.randomUUID`

```ts
randomUUID(): `${string}-${string}-${string}-${string}-${string}`;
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
importKey(format: "jwk", keyData: JsonWebKey, algorithm: AlgorithmIdentifier | RsaHashedImportParams | EcKeyImportParams | HmacImportParams | AesKeyAlgorithm, extractable: boolean, keyUsages: ReadonlyArray<KeyUsage>): Promise<CryptoKey>;
importKey(format: Exclude<KeyFormat, "jwk">, keyData: BufferSource, algorithm: AlgorithmIdentifier | RsaHashedImportParams | EcKeyImportParams | HmacImportParams | AesKeyAlgorithm, extractable: boolean, keyUsages: KeyUsage[]): Promise<CryptoKey>;
importKey(format: Exclude<KeyFormat, "jwk">, keyData: BufferSource, algorithm: AlgorithmIdentifier | RsaHashedImportParams | EcKeyImportParams | HmacImportParams | AesKeyAlgorithm, extractable: boolean, keyUsages: Iterable<KeyUsage>): Promise<CryptoKey>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `SubtleCrypto.prototype.exportKey`

```ts
exportKey(format: "jwk", key: CryptoKey): Promise<JsonWebKey>;
exportKey(format: Exclude<KeyFormat, "jwk">, key: CryptoKey): Promise<ArrayBuffer>;
exportKey(format: KeyFormat, key: CryptoKey): Promise<ArrayBuffer | JsonWebKey>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `SubtleCrypto.prototype.generateKey`

```ts
generateKey(algorithm: "Ed25519" | { name: "Ed25519" }, extractable: boolean, keyUsages: ReadonlyArray<"sign" | "verify">): Promise<CryptoKeyPair>;
generateKey(algorithm: "X25519" | { name: "X25519" }, extractable: boolean, keyUsages: ReadonlyArray<"deriveBits" | "deriveKey">): Promise<CryptoKeyPair>;
generateKey(algorithm: RsaHashedKeyGenParams | EcKeyGenParams, extractable: boolean, keyUsages: ReadonlyArray<KeyUsage>): Promise<CryptoKeyPair>;
generateKey(algorithm: AesKeyGenParams | HmacKeyGenParams | Pbkdf2Params, extractable: boolean, keyUsages: ReadonlyArray<KeyUsage>): Promise<CryptoKey>;
generateKey(algorithm: AlgorithmIdentifier, extractable: boolean, keyUsages: KeyUsage[]): Promise<CryptoKeyPair | CryptoKey>;
generateKey(algorithm: AlgorithmIdentifier, extractable: boolean, keyUsages: Iterable<KeyUsage>): Promise<CryptoKeyPair | CryptoKey>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `SubtleCrypto.prototype.sign`

```ts
sign(algorithm: AlgorithmIdentifier | RsaPssParams | EcdsaParams, key: CryptoKey, data: BufferSource): Promise<ArrayBuffer>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `SubtleCrypto.prototype.verify`

```ts
verify(algorithm: AlgorithmIdentifier | RsaPssParams | EcdsaParams, key: CryptoKey, signature: BufferSource, data: BufferSource): Promise<boolean>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `SubtleCrypto.prototype.encrypt`

```ts
encrypt(algorithm: AlgorithmIdentifier | RsaOaepParams | AesCtrParams | AesCbcParams | AesGcmParams, key: CryptoKey, data: BufferSource): Promise<ArrayBuffer>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `SubtleCrypto.prototype.decrypt`

```ts
decrypt(algorithm: AlgorithmIdentifier | RsaOaepParams | AesCtrParams | AesCbcParams | AesGcmParams, key: CryptoKey, data: BufferSource): Promise<ArrayBuffer>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `SubtleCrypto.prototype.deriveBits`

```ts
deriveBits(algorithm: AlgorithmIdentifier | EcdhKeyDeriveParams | HkdfParams | Pbkdf2Params, baseKey: CryptoKey, length?: number | null): Promise<ArrayBuffer>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `SubtleCrypto.prototype.deriveKey`

```ts
deriveKey(algorithm: AlgorithmIdentifier | EcdhKeyDeriveParams | HkdfParams | Pbkdf2Params, baseKey: CryptoKey, derivedKeyType: AlgorithmIdentifier | AesDerivedKeyParams | HmacImportParams | HkdfParams | Pbkdf2Params, extractable: boolean, keyUsages: KeyUsage[]): Promise<CryptoKey>;
deriveKey(algorithm: AlgorithmIdentifier | EcdhKeyDeriveParams | HkdfParams | Pbkdf2Params, baseKey: CryptoKey, derivedKeyType: AlgorithmIdentifier | AesDerivedKeyParams | HmacImportParams | HkdfParams | Pbkdf2Params, extractable: boolean, keyUsages: Iterable<KeyUsage>): Promise<CryptoKey>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `SubtleCrypto.prototype.wrapKey`

```ts
wrapKey(format: KeyFormat, key: CryptoKey, wrappingKey: CryptoKey, wrapAlgorithm: AlgorithmIdentifier | RsaOaepParams | AesCtrParams | AesCbcParams | AesGcmParams): Promise<ArrayBuffer>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `SubtleCrypto.prototype.unwrapKey`

```ts
unwrapKey(format: KeyFormat, wrappedKey: BufferSource, unwrappingKey: CryptoKey, unwrapAlgorithm: AlgorithmIdentifier | RsaOaepParams | AesCtrParams | AesCbcParams | AesGcmParams, unwrappedKeyAlgorithm: AlgorithmIdentifier | RsaHashedImportParams | EcKeyImportParams | HmacImportParams | AesKeyAlgorithm, extractable: boolean, keyUsages: KeyUsage[]): Promise<CryptoKey>;
unwrapKey(format: KeyFormat, wrappedKey: BufferSource, unwrappingKey: CryptoKey, unwrapAlgorithm: AlgorithmIdentifier | RsaOaepParams | AesCtrParams | AesCbcParams | AesGcmParams, unwrappedKeyAlgorithm: AlgorithmIdentifier | RsaHashedImportParams | EcKeyImportParams | HmacImportParams | AesKeyAlgorithm, extractable: boolean, keyUsages: Iterable<KeyUsage>): Promise<CryptoKey>;
```

As the WHATWG or W3C standard defines it, checked by the selected Web Platform Tests.

### `CryptoKey.prototype.type`

```ts
readonly type: KeyType;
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
