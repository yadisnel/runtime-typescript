// The exports of `rt:crypto` as its contracts declare them, for the programs of the suites until `std/crypto` exists.

import type { Bytes } from "rt:bytes";

export declare function constantTimeEqual(a: Bytes | string, b: Bytes | string): boolean;

export declare class CryptoError extends Error { code: string }

export declare const hash: {
  sha256(data: Bytes | Uint8Array | string): Bytes;
  sha384(data: Bytes | Uint8Array | string): Bytes;
  sha512(data: Bytes | Uint8Array | string): Bytes;
  blake3(data: Bytes | Uint8Array | string, options?: { key?: Bytes; length?: i32 }): Bytes;
  stream(algorithm: "sha256" | "sha384" | "sha512" | "blake3"): Hasher;
};

export declare const hmac: {
  sign(algorithm: "sha256" | "sha384" | "sha512", key: Bytes, data: Bytes | Uint8Array | string): Bytes;
  verify(algorithm: "sha256" | "sha384" | "sha512", key: Bytes, data: Bytes | Uint8Array | string, mac: Bytes): boolean;
};

export declare const aead: {
  encrypt(algorithm: "aes-256-gcm" | "aes-128-gcm" | "chacha20-poly1305" | "xchacha20-poly1305", key: Bytes, plaintext: Bytes | Uint8Array | string, options?: { nonce?: Bytes; aad?: Bytes }): { nonce: Bytes; ciphertext: Bytes };
  decrypt(algorithm: "aes-256-gcm" | "aes-128-gcm" | "chacha20-poly1305" | "xchacha20-poly1305", key: Bytes, nonce: Bytes, ciphertext: Bytes, aad?: Bytes): Bytes;
  seal(key: Bytes, plaintext: Bytes | string, aad?: Bytes): string;
  open(key: Bytes, sealed: string, aad?: Bytes): Bytes;
};

export declare const kdf: {
  hkdf(hash: "sha256" | "sha512", ikm: Bytes, salt: Bytes, info: Bytes | string, length: i32): Bytes;
  pbkdf2(hash: "sha256" | "sha512", password: string | Bytes, salt: Bytes, iterations: i32, length: i32): Promise<Bytes>;
  argon2id(password: string | Bytes, salt: Bytes, options?: { memoryKiB?: i32; iterations?: i32; parallelism?: i32; length?: i32 }): Promise<Bytes>;
};

export declare const sign: {
  ed25519: {
    generate(): { publicKey: Bytes; secretKey: Bytes };
    sign(secretKey: Bytes, message: Bytes | string): Bytes;
    verify(publicKey: Bytes, message: Bytes | string, signature: Bytes): boolean;
  };
  ecdsa: {
    sign(curve: "p256" | "p384", privateKeyPem: string, message: Bytes | string): Bytes;
    verify(curve: "p256" | "p384", publicKeyPem: string, message: Bytes | string, signature: Bytes): boolean;
  };
  rsa: {
    sign(scheme: "pkcs1-sha256" | "pss-sha256", privateKeyPem: string, message: Bytes | string): Bytes;
    verify(scheme: "pkcs1-sha256" | "pss-sha256", publicKeyPem: string, message: Bytes | string, signature: Bytes): boolean;
  };
};

export declare const x25519: {
  generate(): { publicKey: Bytes; secretKey: Bytes };
  agree(secretKey: Bytes, peerPublicKey: Bytes): Bytes;
};

export declare const random: {
  bytes(n: i32): Bytes;
  int(min: i64, max: i64): i64;
  token(bytes?: i32): string;
  uuid(version?: 4 | 7): string;
};

export declare const keys: {
  parsePem(pem: string): { type: string; der: Bytes }[];
  generateEcdsa(curve: "p256" | "p384"): { privateKeyPem: string; publicKeyPem: string };
  generateRsa(bits: 2048 | 3072 | 4096): Promise<{ privateKeyPem: string; publicKeyPem: string }>;
};

// What the contracts name and do not declare.

export interface Hasher { update(data: Bytes | Uint8Array | string): Hasher; digest(): Bytes }
