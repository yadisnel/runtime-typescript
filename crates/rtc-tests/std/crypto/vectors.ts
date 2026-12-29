// The vectors of Wycheproof and of NIST CAVP through `rt:crypto` (046 T002). Each line has how many cases of a file end in
// each way, and the cases whose end is not the one that the file says.
// @data: aes_gcm crates/rt-crypto/tests/data/wycheproof/aes_gcm_test.json
// @data: chacha crates/rt-crypto/tests/data/wycheproof/chacha20_poly1305_test.json
// @data: xchacha crates/rt-crypto/tests/data/wycheproof/xchacha20_poly1305_test.json
// @data: ecdsa_p256 crates/rt-crypto/tests/data/wycheproof/ecdsa_secp256r1_sha256_test.json
// @data: ecdsa_p384 crates/rt-crypto/tests/data/wycheproof/ecdsa_secp384r1_sha384_test.json
// @data: ed25519 crates/rt-crypto/tests/data/wycheproof/ed25519_test.json
// @data: rsa_pkcs1 crates/rt-crypto/tests/data/wycheproof/rsa_signature_2048_sha256_test.json
// @data: rsa_pss crates/rt-crypto/tests/data/wycheproof/rsa_pss_2048_sha256_mgf1_32_test.json
// @data: hkdf_sha256 crates/rt-crypto/tests/data/wycheproof/hkdf_sha256_test.json
// @data: hkdf_sha512 crates/rt-crypto/tests/data/wycheproof/hkdf_sha512_test.json
// @data: hmac_sha256 crates/rt-crypto/tests/data/wycheproof/hmac_sha256_test.json
// @data: hmac_sha384 crates/rt-crypto/tests/data/wycheproof/hmac_sha384_test.json
// @data: hmac_sha512 crates/rt-crypto/tests/data/wycheproof/hmac_sha512_test.json
// @data: x25519 crates/rt-crypto/tests/data/wycheproof/x25519_test.json
// @data: sha384 crates/rt-crypto/tests/data/cavp/SHA384ShortMsg.rsp
// @data: sha512 crates/rt-crypto/tests/data/cavp/SHA512ShortMsg.rsp
// @filename: main.ts
import { Bytes } from "rt:bytes";
import { aead, constantTimeEqual, CryptoError, hash, hmac, kdf, sign, x25519 } from "rt:crypto";
import { i32, i64 } from "rt:num";
import { text as aesGcm } from "./aes_gcm.ts";
import { text as chacha } from "./chacha.ts";
import { text as ecdsaP256 } from "./ecdsa_p256.ts";
import { text as ecdsaP384 } from "./ecdsa_p384.ts";
import { text as ed25519 } from "./ed25519.ts";
import { text as hkdfSha256 } from "./hkdf_sha256.ts";
import { text as hkdfSha512 } from "./hkdf_sha512.ts";
import { text as hmacSha256 } from "./hmac_sha256.ts";
import { text as hmacSha384 } from "./hmac_sha384.ts";
import { text as hmacSha512 } from "./hmac_sha512.ts";
import { text as rsaPkcs1 } from "./rsa_pkcs1.ts";
import { text as rsaPss } from "./rsa_pss.ts";
import { text as sha384 } from "./sha384.ts";
import { text as sha512 } from "./sha512.ts";
import { text as x25519Cases } from "./x25519.ts";
import { text as xchacha } from "./xchacha.ts";

const lines: string[] = [];

/** A case of a file with what its group says. */
class Case {
  readonly #fields: Map<string, unknown>;

  constructor(group: Map<string, unknown>, test: unknown) {
    this.#fields = new Map([...group, ...fieldsOf(test)]);
  }

  text(name: string): string {
    const value = this.#fields.get(name);
    if (typeof value !== "string") {
      throw new Error(`no text ${name}`);
    }
    return value;
  }

  number(name: string): number {
    const value = this.#fields.get(name);
    if (typeof value !== "number") {
      throw new Error(`no number ${name}`);
    }
    return value;
  }

  hex(name: string): Bytes {
    return Bytes.view(Uint8Array.fromHex(this.text(name)));
  }
}

function fieldsOf(value: unknown): Map<string, unknown> {
  if (typeof value !== "object" || value === null) {
    throw new Error("no object");
  }
  return new Map(Object.entries(value));
}

function listOf(value: unknown): unknown[] {
  if (!Array.isArray(value)) {
    throw new Error("no list");
  }
  const items: unknown[] = [];
  for (const item of value) {
    items.push(item);
  }
  return items;
}

const NOT_OFFERED = "not offered";

/** Runs the cases of `file`. The verdict of one is "valid", "invalid", the code of its error or `NOT_OFFERED`. */
function suite(name: string, file: string, verdict: (test: Case) => string): void {
  const counts = new Map<string, number>();
  const wrong: number[] = [];
  for (const item of listOf(fieldsOf(JSON.parse(file)).get("testGroups"))) {
    const group = fieldsOf(item);
    const tests = listOf(group.get("tests"));
    group.delete("tests");
    for (const test of tests) {
      const given = new Case(group, test);
      const got = verdictOf(given, verdict);
      counts.set(got, (counts.get(got) ?? 0) + 1);
      const expected = given.text("result");
      const isJudged = expected !== "acceptable" && got !== NOT_OFFERED;
      if (isJudged && (expected === "valid") !== (got === "valid")) {
        wrong.push(given.number("tcId"));
      }
    }
  }
  const ends = [...counts].sort(([a], [b]) => (a < b ? -1 : 1)).map(([end, count]) => `${count} ${end}`);
  lines.push(`${name}: ${ends.join(", ")}; wrong: ${wrong.length === 0 ? "none" : wrong.join(" ")}`);
}

function verdictOf(test: Case, verdict: (test: Case) => string): string {
  try {
    return verdict(test);
  } catch (error) {
    if (error instanceof CryptoError) {
      return error.code;
    }
    throw error;
  }
}

function said(isValid: boolean): string {
  return isValid ? "valid" : "invalid";
}

type Cipher = "aes-256-gcm" | "aes-128-gcm" | "chacha20-poly1305" | "xchacha20-poly1305";

function encryption(cipher: Cipher, test: Case): string {
  const [key, nonce, aad] = [test.hex("key"), test.hex("iv"), test.hex("aad")];
  const sealed = Bytes.concat([test.hex("ct"), test.hex("tag")]);
  const isGcm = cipher === "aes-256-gcm" || cipher === "aes-128-gcm";
  const own = cipher === "xchacha20-poly1305" ? 24 : 12;
  if (isGcm ? nonce.length < 12 || nonce.length > 128 : nonce.length !== own) {
    const code = verdictOf(test, () => aead.decrypt(cipher, key, nonce, sealed, aad).toHex());
    return code === "ERR_CRYPTO_INPUT" ? NOT_OFFERED : code;
  }
  const plaintext = aead.decrypt(cipher, key, nonce, sealed, aad);
  const again = aead.encrypt(cipher, key, plaintext, { nonce, aad });
  return said(constantTimeEqual(plaintext, test.hex("msg")) && constantTimeEqual(again.ciphertext, sealed));
}

function encryptions(): void {
  suite("aes-gcm", aesGcm, (test) => {
    const size = test.number("keySize");
    return size === 192 ? NOT_OFFERED : encryption(size === 128 ? "aes-128-gcm" : "aes-256-gcm", test);
  });
  suite("chacha20-poly1305", chacha, (test) => encryption("chacha20-poly1305", test));
  suite("xchacha20-poly1305", xchacha, (test) => encryption("xchacha20-poly1305", test));
}

function signatures(): void {
  suite("ecdsa p256", ecdsaP256, (test) => {
    return said(sign.ecdsa.verify("p256", test.text("publicKeyPem"), test.hex("msg"), test.hex("sig")));
  });
  suite("ecdsa p384", ecdsaP384, (test) => {
    return said(sign.ecdsa.verify("p384", test.text("publicKeyPem"), test.hex("msg"), test.hex("sig")));
  });
  suite("rsa pkcs1", rsaPkcs1, (test) => {
    return said(sign.rsa.verify("pkcs1-sha256", test.text("publicKeyPem"), test.hex("msg"), test.hex("sig")));
  });
  suite("rsa pss", rsaPss, (test) => {
    return said(sign.rsa.verify("pss-sha256", test.text("publicKeyPem"), test.hex("msg"), test.hex("sig")));
  });
  suite("ed25519", ed25519, (test) => {
    // The 32 bytes of the key are the last ones of its DER.
    const key = test.hex("publicKeyDer").slice(12);
    return said(sign.ed25519.verify(key, test.hex("msg"), test.hex("sig")));
  });
}

type Sha = "sha256" | "sha384" | "sha512";

/** The function gives whole codes only, so a case with a cut one compares its start. */
function mac(algorithm: Sha, test: Case): string {
  const [key, message, tag] = [test.hex("key"), test.hex("msg"), test.hex("tag")];
  const whole = hmac.sign(algorithm, key, message);
  const isSame = constantTimeEqual(whole.slice(0, tag.length), tag);
  const isWhole = tag.length === whole.length;
  if (hmac.verify(algorithm, key, message, tag) !== (isSame && isWhole)) {
    throw new Error("the two functions do not agree");
  }
  return said(isSame);
}

function derived(algorithm: "sha256" | "sha512", test: Case): string {
  const length = i32(test.number("size"));
  const key = kdf.hkdf(algorithm, test.hex("ikm"), test.hex("salt"), test.hex("info"), length);
  return said(constantTimeEqual(key, test.hex("okm")));
}

/** The cases of a file of CAVP: a length in bits, a message and its hash. */
function hashes(name: string, file: string, algorithm: "sha384" | "sha512"): void {
  let length: i64 = 0;
  let message = Bytes.empty();
  let [count, wrong] = [0, 0];
  for (const line of file.split("\n")) {
    const [field, value] = line.trim().split(" = ");
    if (field === "Len") {
      length = i64(Number(value) / 8);
    } else if (field === "Msg" && value !== undefined) {
      message = Bytes.view(Uint8Array.fromHex(value)).slice(0, length);
    } else if (field === "MD" && value !== undefined) {
      const whole = algorithm === "sha384" ? hash.sha384(message) : hash.sha512(message);
      const half = i64(Math.trunc(Number(length) / 2));
      const parts = hash.stream(algorithm).update(message.slice(0, half)).update(message.slice(half)).digest();
      count += 1;
      wrong += whole.toHex() === value && parts.toHex() === value ? 0 : 1;
    }
  }
  lines.push(`${name}: ${count} valid; wrong: ${wrong === 0 ? "none" : wrong}`);
}

export function run(): string {
  encryptions();
  signatures();
  suite("hmac sha256", hmacSha256, (test) => mac("sha256", test));
  suite("hmac sha384", hmacSha384, (test) => mac("sha384", test));
  suite("hmac sha512", hmacSha512, (test) => mac("sha512", test));
  suite("hkdf sha256", hkdfSha256, (test) => derived("sha256", test));
  suite("hkdf sha512", hkdfSha512, (test) => derived("sha512", test));
  suite("x25519", x25519Cases, (test) => {
    return said(constantTimeEqual(x25519.agree(test.hex("private"), test.hex("public")), test.hex("shared")));
  });
  hashes("cavp sha384", sha384, "sha384");
  hashes("cavp sha512", sha512, "sha512");
  return lines.join("\n");
}
