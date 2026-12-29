// @environment
// `crypto` and `crypto.subtle` (021 FR-009). The `.out` is what Node 24 writes.
const lines: string[] = [];

function out(...values: unknown[]): void {
  lines.push(values.join(" "));
}

const encoder = new TextEncoder();
const text = encoder.encode("the message");

function hex(data: ArrayBuffer): string {
  return [...new Uint8Array(data)].map((byte) => byte.toString(16).padStart(2, "0")).join("");
}

function bytes(from: string): Uint8Array<ArrayBuffer> {
  const pairs = from.match(/../g) ?? [];
  return new Uint8Array(pairs.map((pair) => Number.parseInt(pair, 16)));
}

async function failure(work: () => Promise<unknown>): Promise<string> {
  try {
    await work();
    return "no error";
  } catch (error) {
    return error instanceof Error ? error.name : "no Error";
  }
}

function told(key: CryptoKey): string {
  return `${key.type} ${key.extractable} ${key.algorithm.name} ${key.usages.join()}`;
}

async function digests(): Promise<void> {
  for (const name of ["SHA-1", "sha-256", "SHA-384", "SHA-512"]) {
    out(name, hex(await crypto.subtle.digest(name, text)));
  }
  out(hex(await crypto.subtle.digest({ name: "SHA-256" }, new DataView(text.buffer, 4, 3))));
  out(hex(await crypto.subtle.digest("SHA-256", new ArrayBuffer(0))));
  out(await failure(() => crypto.subtle.digest("MD5", text)));
}

async function hmac(): Promise<void> {
  const algorithm = { name: "HMAC", hash: "SHA-256" };
  const key = await crypto.subtle.importKey("raw", encoder.encode("key"), algorithm, true, ["sign", "verify"]);
  out(told(key));
  const signature = await crypto.subtle.sign("HMAC", key, text);
  out(hex(signature));
  out(await crypto.subtle.verify("hmac", key, signature, text));
  out(await crypto.subtle.verify("HMAC", key, signature.slice(1), text));
  const jwk = await crypto.subtle.exportKey("jwk", key);
  out(jwk.kty, jwk.k, jwk.alg, jwk.key_ops?.join(), jwk.ext);
  const again = await crypto.subtle.importKey("jwk", jwk, algorithm, false, ["verify"]);
  out(told(again), await crypto.subtle.verify("HMAC", again, signature, text));
  out(await failure(() => crypto.subtle.sign("HMAC", again, text)));
  // Node calls it `InvalidAccessException`.
  out((await failure(() => crypto.subtle.exportKey("raw", again))).startsWith("InvalidAccess"));
  const other = { name: "HMAC", hash: "SHA-512" };
  out(await failure(() => crypto.subtle.importKey("jwk", jwk, other, false, ["verify"])));
  out(await failure(() => crypto.subtle.importKey("raw", text, other, false, [])));
  out(await failure(() => crypto.subtle.importKey("raw", text, other, false, ["encrypt"])));
  const made = await crypto.subtle.generateKey({ name: "HMAC", hash: "SHA-384" }, true, ["sign"]);
  out((await crypto.subtle.exportKey("raw", made)).byteLength);
}

async function aes(): Promise<void> {
  const secret = bytes("000102030405060708090a0b0c0d0e0f");
  const iv = bytes("101112131415161718191a1b1c1d1e1f");
  const usages: KeyUsage[] = ["encrypt", "decrypt", "wrapKey", "unwrapKey"];
  const gcm = await crypto.subtle.importKey("raw", secret, "AES-GCM", true, usages);
  const short = { name: "AES-GCM", iv: iv.subarray(0, 12), additionalData: text, tagLength: 96 };
  for (const params of [{ name: "AES-GCM", iv: iv.subarray(0, 12) }, short]) {
    const sealed = await crypto.subtle.encrypt(params, gcm, text);
    out(hex(sealed), new TextDecoder().decode(await crypto.subtle.decrypt(params, gcm, sealed)));
    new Uint8Array(sealed)[0] = 0;
    out(await failure(() => crypto.subtle.decrypt(params, gcm, sealed)));
  }
  out(await failure(() => crypto.subtle.encrypt({ name: "AES-GCM", iv, tagLength: 100 }, gcm, text)));
  out(await failure(() => crypto.subtle.encrypt({ name: "AES-CBC", iv }, gcm, text)));

  const cbc = await crypto.subtle.importKey("raw", secret, "AES-CBC", true, usages);
  const encrypted = await crypto.subtle.encrypt({ name: "AES-CBC", iv }, cbc, text);
  out(hex(encrypted), hex(await crypto.subtle.decrypt({ name: "AES-CBC", iv }, cbc, encrypted)));
  out(await failure(() => crypto.subtle.encrypt({ name: "AES-CBC", iv: text }, cbc, text)));

  const ctr = await crypto.subtle.importKey("raw", secret, "AES-CTR", true, usages);
  const counter = bytes("ffffffffffffffffffffffffffffffff");
  const long = new Uint8Array(40);
  for (const length of [2, 64, 128]) {
    out(hex(await crypto.subtle.encrypt({ name: "AES-CTR", counter, length }, ctr, long)));
  }
  out(await failure(() => crypto.subtle.encrypt({ name: "AES-CTR", counter, length: 1 }, ctr, long)));
  out(await failure(() => crypto.subtle.encrypt({ name: "AES-CTR", counter, length: 0 }, ctr, long)));

  const wrapping = await crypto.subtle.importKey("raw", secret, "AES-KW", false, ["wrapKey", "unwrapKey"]);
  const wrapped = await crypto.subtle.wrapKey("raw", gcm, wrapping, "AES-KW");
  out(hex(wrapped));
  const back = await crypto.subtle.unwrapKey("raw", wrapped, wrapping, "AES-KW", "AES-CBC", true, ["encrypt"]);
  out(told(back), hex(await crypto.subtle.exportKey("raw", back)));
  const inJwk = await crypto.subtle.wrapKey("jwk", cbc, gcm, short);
  const fromJwk = await crypto.subtle.unwrapKey("jwk", inJwk, gcm, short, "AES-CBC", true, ["decrypt"]);
  out(told(fromJwk), hex(await crypto.subtle.exportKey("raw", fromJwk)));
  out(await failure(() => crypto.subtle.importKey("raw", text, "AES-GCM", true, usages)));
  out(await failure(() => crypto.subtle.generateKey({ name: "AES-GCM", length: 100 }, true, usages)));
  const made = await crypto.subtle.generateKey({ name: "AES-GCM", length: 256 }, true, usages);
  out(told(made), (await crypto.subtle.exportKey("raw", made)).byteLength);
}

async function derivations(): Promise<void> {
  const usages: KeyUsage[] = ["deriveBits", "deriveKey"];
  const salt = encoder.encode("salt");
  const password = await crypto.subtle.importKey("raw", text, "PBKDF2", false, usages);
  const slow = { name: "PBKDF2", salt, iterations: 1000, hash: "SHA-512" };
  out(hex(await crypto.subtle.deriveBits(slow, password, 256)));
  out(await failure(() => crypto.subtle.deriveBits({ ...slow, iterations: 0 }, password, 256)));
  out(await failure(() => crypto.subtle.deriveBits(slow, password, 12)));
  const seed = await crypto.subtle.importKey("raw", text, "HKDF", false, usages);
  const quick = { name: "HKDF", salt, info: text, hash: "SHA-1" };
  out(hex(await crypto.subtle.deriveBits(quick, seed, 128)));
  const key = await crypto.subtle.deriveKey(quick, seed, { name: "AES-GCM", length: 192 }, true, ["encrypt"]);
  out(told(key), hex(await crypto.subtle.exportKey("raw", key)));
  out(await failure(() => crypto.subtle.importKey("raw", text, "HKDF", true, usages)));
}

/** Signs and verifies with a new pair, and with what its keys are after they leave the program and come back. */
async function signatures(
  made: Promise<CryptoKeyPair>,
  algorithm: AlgorithmIdentifier | RsaHashedImportParams | EcKeyImportParams,
  signing: AlgorithmIdentifier | RsaPssParams | EcdsaParams,
): Promise<void> {
  const pair = await made;
  out(told(pair.privateKey), told(pair.publicKey));
  const signature = await crypto.subtle.sign(signing, pair.privateKey, text);
  out(signature.byteLength, await crypto.subtle.verify(signing, pair.publicKey, signature, text));
  out(await crypto.subtle.verify(signing, pair.publicKey, signature, encoder.encode("another")));
  const hidden = await crypto.subtle.exportKey("pkcs8", pair.privateKey);
  const inside = await crypto.subtle.importKey("pkcs8", hidden, algorithm, true, ["sign"]);
  const open = await crypto.subtle.exportKey("spki", pair.publicKey);
  const outside = await crypto.subtle.importKey("spki", open, algorithm, true, ["verify"]);
  const second = await crypto.subtle.sign(signing, inside, text);
  out(await crypto.subtle.verify(signing, outside, second, text));
  const jwk = await crypto.subtle.exportKey("jwk", inside);
  out(jwk.kty, jwk.crv, jwk.alg, jwk.key_ops?.join(), Object.keys(jwk).length);
  const fromJwk = await crypto.subtle.importKey("jwk", jwk, algorithm, false, ["sign"]);
  const third = await crypto.subtle.sign(signing, fromJwk, text);
  out(await crypto.subtle.verify(signing, outside, third, text));
  out(await failure(() => crypto.subtle.sign(signing, pair.publicKey, text)));
  // The standard says `InvalidAccessError`, and Node `NotSupportedError`.
  out((await failure(() => crypto.subtle.exportKey("spki", pair.privateKey))) !== "no error");
  out(await failure(() => crypto.subtle.importKey("spki", hidden, algorithm, true, ["verify"])));
}

async function agreements(): Promise<void> {
  for (const algorithm of [{ name: "ECDH", namedCurve: "P-256" }, { name: "ECDH", namedCurve: "P-384" }]) {
    const one = await crypto.subtle.generateKey(algorithm, true, ["deriveBits"]);
    const two = await crypto.subtle.generateKey(algorithm, true, ["deriveBits"]);
    const first = await crypto.subtle.deriveBits({ name: "ECDH", public: two.publicKey }, one.privateKey, 128);
    const second = await crypto.subtle.deriveBits({ name: "ECDH", public: one.publicKey }, two.privateKey, 128);
    out(told(one.publicKey), hex(first) === hex(second), first.byteLength);
    const raw = await crypto.subtle.exportKey("raw", one.publicKey);
    const back = await crypto.subtle.importKey("raw", raw, algorithm, true, []);
    out(raw.byteLength, told(back));
    new Uint8Array(raw)[5]! ^= 1;
    out(await failure(() => crypto.subtle.importKey("raw", raw, algorithm, true, [])));
  }
  const scalar = {
    kty: "OKP",
    crv: "X25519",
    d: "dwdtCnMYpX08FsFyUbJmRd9ML4frwJkqsXf7pR25LCo",
    x: "hSDwCYkwp1R0i33ctD73Wg2_Og0mOBr066SpjqqbTmo",
  };
  const mine = await crypto.subtle.importKey("jwk", scalar, "X25519", true, ["deriveBits"]);
  const other = bytes("de9edb7d7b7dc1b4d35b61c2ece435373f8343c85b78674dadfc7e146f882b4f");
  const theirs = await crypto.subtle.importKey("raw", other, "X25519", true, []);
  out(hex(await crypto.subtle.deriveBits({ name: "X25519", public: theirs }, mine, null)));
  out(hex(await crypto.subtle.deriveBits({ name: "X25519", public: theirs }, mine, 12)));
  out(hex(await crypto.subtle.exportKey("pkcs8", mine)));
  out(hex(await crypto.subtle.exportKey("spki", theirs)));
}

async function rsa(): Promise<void> {
  const publicExponent = new Uint8Array([1, 0, 1]);
  const algorithm = { name: "RSA-OAEP", modulusLength: 2048, publicExponent, hash: "SHA-256" };
  const pair = await crypto.subtle.generateKey(algorithm, true, ["encrypt", "decrypt", "wrapKey"]);
  out(told(pair.privateKey), told(pair.publicKey));
  const params = { name: "RSA-OAEP", label: text };
  const sealed = await crypto.subtle.encrypt(params, pair.publicKey, text);
  out(sealed.byteLength, new TextDecoder().decode(await crypto.subtle.decrypt(params, pair.privateKey, sealed)));
  out(await failure(() => crypto.subtle.decrypt("RSA-OAEP", pair.privateKey, sealed)));
  out(await failure(() => crypto.subtle.encrypt(params, pair.publicKey, new Uint8Array(200))));
}

function random(): void {
  const array = new Uint32Array(4);
  out(crypto.getRandomValues(array) === array, array.some((value) => value !== 0));
  out(/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/.test(crypto.randomUUID()));
  out(crypto.randomUUID() === crypto.randomUUID());
  for (const wrong of [new Uint8Array(65537), new Float64Array(1)]) {
    try {
      crypto.getRandomValues(wrong);
    } catch (error) {
      out(error instanceof Error ? error.name : "no Error");
    }
  }
}

export async function run(): Promise<string> {
  await digests();
  await hmac();
  await aes();
  await derivations();
  const both: KeyUsage[] = ["sign", "verify"];
  const edwards = { name: "Ed25519" } as const;
  await signatures(crypto.subtle.generateKey(edwards, true, ["sign", "verify"]), edwards, "Ed25519");
  const short = { name: "ECDSA", namedCurve: "P-256" };
  await signatures(crypto.subtle.generateKey(short, true, both), short, { name: "ECDSA", hash: "SHA-512" });
  const long = { name: "ECDSA", namedCurve: "P-384" };
  await signatures(crypto.subtle.generateKey(long, true, both), long, { name: "ECDSA", hash: "SHA-256" });
  const publicExponent = new Uint8Array([1, 0, 1]);
  const size = { modulusLength: 2048, publicExponent, hash: "SHA-256" };
  const old = { name: "RSASSA-PKCS1-v1_5", ...size };
  await signatures(crypto.subtle.generateKey(old, true, both), old, "RSASSA-PKCS1-v1_5");
  const salted = { name: "RSA-PSS", ...size };
  await signatures(crypto.subtle.generateKey(salted, true, both), salted, { name: "RSA-PSS", saltLength: 20 });
  await agreements();
  await rsa();
  random();
  return lines.join("\n");
}
