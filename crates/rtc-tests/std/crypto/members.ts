// Every function of `rt:crypto` (046 T004 to T006). The values are those that `node:crypto` gives, and those of BLAKE3 and
// Ed25519 are of their official vectors.
import { Bytes } from "rt:bytes";
import {
  constantTimeEqual, CryptoError, hash, hmac, kdf, keys, random, sign, x25519,
} from "rt:crypto";

const lines: string[] = [];

function show<T>(name: string, value: T): void {
  lines.push(`${name}: ${String(value)}`);
}

function described(error: unknown): string {
  return error instanceof CryptoError ? `${error.code}: ${error.message}` : "other";
}

function thrown(action: () => void): string {
  try {
    action();
    return "nothing";
  } catch (error) {
    return described(error);
  }
}

async function rejected(promise: Promise<unknown>): Promise<string> {
  try {
    await promise;
    return "nothing";
  } catch (error) {
    return described(error);
  }
}

function hashes(): void {
  show("sha256", hash.sha256("abc").toHex());
  show("sha384", hash.sha384("abc").toHex());
  show("sha512", hash.sha512("abc").toHex());
  show("blake3", hash.blake3("").toHex());
  const array = new Uint8Array([120, 97, 98, 99, 120]);
  const expected = hash.sha256("abc").toHex();
  show("part of an array", hash.sha256(array.subarray(1, 4)).toHex() === expected);
  show("part of bytes", hash.sha256(Bytes.from(array).slice(1, 4)).toHex() === expected);
  show("lone surrogate", hash.sha256("\ud800").toHex() === hash.sha256("\ufffd").toHex());
  const key = Bytes.from("whats the Elvish word for friend");
  show("keyed", hash.blake3("", { key }).toHex());
  show("length", hash.blake3("", { length: 40 }).toHex());
  show("blake3 key", thrown(() => hash.blake3("", { key: key.slice(1) })));
  show("blake3 length", thrown(() => hash.blake3("", { length: 0 })));
  const parts = hash.stream("sha256").update("a").update(Bytes.from("b"));
  const early = parts.digest().toHex();
  show("stream", `${early === hash.sha256("ab").toHex()} ${parts.update("c").digest().toHex() === expected}`);
  const names: ("sha384" | "sha512" | "blake3")[] = ["sha384", "sha512", "blake3"];
  show("lengths", names.map((name) => hash.stream(name).update("abc").digest().length).join());
}

function codes(): void {
  const key = Bytes.from("Jefe");
  const data = "what do ya want for nothing?";
  const mac = hmac.sign("sha256", key, data);
  show("hmac", mac.toHex());
  show("hmac sha384", hmac.sign("sha384", key, data).toHex());
  show("hmac sha512", hmac.sign("sha512", key, data).toHex());
  show("verify", hmac.verify("sha256", key, data, mac));
  show("verify others", [
    hmac.verify("sha256", key, `${data} `, mac),
    hmac.verify("sha256", key, data, mac.slice(0, 31)),
    hmac.verify("sha256", key, data, Bytes.empty()),
    hmac.verify("sha512", key, data, mac),
  ].join());
  show("equal", [constantTimeEqual("año", Bytes.from("año")), constantTimeEqual("a", "b"), constantTimeEqual("a", "ab")].join());
}

async function derivations(): Promise<void> {
  const salt = Bytes.from("salt of the key!");
  show("hkdf", kdf.hkdf("sha256", Bytes.from("secret"), salt, "info", 42).toHex());
  show("hkdf sha512", kdf.hkdf("sha512", Bytes.from("secret"), salt, Bytes.from("info"), 42).toHex());
  show("hkdf length", thrown(() => kdf.hkdf("sha256", Bytes.from("secret"), salt, "", 8161)));
  const order: string[] = [];
  const slow = kdf.pbkdf2("sha256", "password", salt, 1000, 32).then((made) => {
    order.push("key");
    return made;
  });
  order.push("after");
  await Promise.resolve();
  order.push("microtask");
  const [first, second, third] = await Promise.all([
    slow,
    kdf.pbkdf2("sha512", Bytes.from("password"), salt, 10, 20),
    kdf.argon2id("password", salt, { memoryKiB: 64, iterations: 2, parallelism: 2, length: 24 }),
  ]);
  show("pbkdf2", first.toHex());
  show("pbkdf2 sha512", second.toHex());
  show("argon2id", third.toHex());
  show("order", order.join());
  show("iterations", await rejected(kdf.pbkdf2("sha256", "password", salt, 0, 32)));
  show("negative", await rejected(kdf.pbkdf2("sha256", "password", salt, 1, -1)));
  show("memory", await rejected(kdf.argon2id("password", salt, { memoryKiB: 2_000_000_000 })));
  show("salt", (await rejected(kdf.argon2id("password", Bytes.from("short")))).split(":")[0]);
}

function signatures(): void {
  // The second vector of RFC 8032, section 7.1.
  const secret = Bytes.view(Uint8Array.fromHex("4ccd089b28ff96da9db6c346ec114e0f5b8a319f35aba624da8cf6ed4fb8a6fb"));
  show("ed25519", sign.ed25519.sign(secret, "r").toHex());
  const pair = sign.ed25519.generate();
  const signature = sign.ed25519.sign(pair.secretKey, "text");
  show("own pair", [
    pair.publicKey.length,
    pair.secretKey.length,
    sign.ed25519.verify(pair.publicKey, "text", signature),
    sign.ed25519.verify(pair.publicKey, "other", signature),
    sign.ed25519.verify(sign.ed25519.generate().publicKey, "text", signature),
  ].join());
  show("ed25519 key", thrown(() => sign.ed25519.sign(secret.slice(1), "r")));
  for (const curve of ["p256", "p384"] as const) {
    const { privateKeyPem, publicKeyPem } = keys.generateEcdsa(curve);
    const made = sign.ecdsa.sign(curve, privateKeyPem, "text");
    const other = keys.generateEcdsa(curve).publicKeyPem;
    show(curve, [
      sign.ecdsa.verify(curve, publicKeyPem, Bytes.from("text"), made),
      sign.ecdsa.verify(curve, publicKeyPem, "other", made),
      sign.ecdsa.verify(curve, other, "text", made),
    ].join());
  }
  const p256 = keys.generateEcdsa("p256");
  show("other curve", thrown(() => sign.ecdsa.sign("p384", p256.privateKeyPem, "text")).split(":")[0]);
  show("no key", thrown(() => sign.ecdsa.sign("p256", "text", "text")).split(":")[0]);
}

async function pems(): Promise<void> {
  const { privateKeyPem, publicKeyPem } = await keys.generateRsa(2048);
  for (const scheme of ["pkcs1-sha256", "pss-sha256"] as const) {
    const made = sign.rsa.sign(scheme, privateKeyPem, "text");
    show(scheme, [
      made.length,
      sign.rsa.verify(scheme, publicKeyPem, "text", made),
      sign.rsa.verify(scheme, publicKeyPem, "other", made),
    ].join());
  }
  const blocks = keys.parsePem(`a note\n${privateKeyPem}\n${publicKeyPem}`);
  show("blocks", blocks.map((block) => `${block.type} ${block.der.at(0)}`).join());
  show("empty text", keys.parsePem("").length);
  show("cut", thrown(() => keys.parsePem(privateKeyPem.slice(0, 100))));
}

function shared(): void {
  const [one, other] = [x25519.generate(), x25519.generate()];
  const secret = x25519.agree(one.secretKey, other.publicKey);
  show("x25519", `${secret.length} ${constantTimeEqual(secret, x25519.agree(other.secretKey, one.publicKey))}`);
  show("zeros", thrown(() => x25519.agree(one.secretKey, Bytes.view(new Uint8Array(32)))).split(":")[0]);
}

function randoms(): void {
  show("bytes", `${random.bytes(0).length} ${random.bytes(100).length} ${random.bytes(8).toHex() === random.bytes(8).toHex()}`);
  show("negative bytes", thrown(() => random.bytes(-1)).split(":")[0]);
  const seen = new Set<string>();
  for (let round = 0; round < 500; round += 1) {
    seen.add(String(random.int(-2, 3)));
  }
  show("int", [...seen].map(Number).sort((a, b) => a - b).join());
  show("wide int", random.int(-9223372036854775808, 9223372036854775807) !== random.int(-9223372036854775808, 9223372036854775807));
  show("empty range", thrown(() => random.int(3, 3)).split(":")[0]);
  show("token", `${random.token().length} ${random.token(3).length} ${/^[\w-]+$/.test(random.token(100))}`);
  const form = (version: string): RegExp => new RegExp(`^[0-9a-f]{8}-[0-9a-f]{4}-${version}[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$`);
  show("uuid", `${form("4").test(random.uuid())} ${form("4").test(random.uuid(4))} ${form("7").test(random.uuid(7))}`);
  const before = Date.now();
  const time = Number.parseInt(random.uuid(7).replace("-", "").slice(0, 12), 16);
  show("time", time >= before && time <= Date.now());
}

export async function run(): Promise<string> {
  hashes();
  codes();
  await derivations();
  signatures();
  await pems();
  shared();
  randoms();
  return lines.join("\n");
}
