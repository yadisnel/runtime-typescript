// @environment
// The vectors of Wycheproof through `crypto.subtle`. Each line has how many cases of a file end in each
// way, and the cases whose end is not the one that the file says. Node 24 refuses the nonces of AES-GCM under 12 bytes
// and those over 128, which are 40 cases, and gives a `DataError` for the empty text in 27 of AES-KW.
// @data: wycheproof crates/rtc-tests/shared/wycheproof.ts
// @data: aes_cbc crates/rt-crypto/tests/data/wycheproof/aes_cbc_pkcs5_test.json
// @data: aes_gcm crates/rt-crypto/tests/data/wycheproof/aes_gcm_test.json
// @data: aes_kw crates/rt-crypto/tests/data/wycheproof/aes_wrap_test.json
// @data: oaep crates/rt-crypto/tests/data/wycheproof/rsa_oaep_2048_sha256_mgf1sha256_test.json
// @data: oaep_misc crates/rt-crypto/tests/data/wycheproof/rsa_oaep_misc_test.json
// @filename: main.ts
import { text as aesCbc } from "./aes_cbc.ts";
import { text as aesGcm } from "./aes_gcm.ts";
import { text as aesKw } from "./aes_kw.ts";
import { text as oaep } from "./oaep.ts";
import { text as oaepMisc } from "./oaep_misc.ts";
import { bytesOf, type Case, isEqual, NOT_OFFERED, said, suite } from "./wycheproof.ts";

const { subtle } = crypto;
const HASHES = ["SHA-1", "SHA-256", "SHA-384", "SHA-512"];
const AES_BITS = [128, 192, 256];

async function gcm(test: Case): Promise<string> {
  if (!AES_BITS.includes(test.number("keySize"))) {
    return NOT_OFFERED;
  }
  const key = await subtle.importKey("raw", test.hex("key"), "AES-GCM", false, ["encrypt", "decrypt"]);
  const params = {
    name: "AES-GCM",
    iv: test.hex("iv"),
    additionalData: test.hex("aad"),
    tagLength: test.number("tagSize"),
  };
  const sealed = bytesOf(test.text("ct") + test.text("tag"));
  const message = test.hex("msg");
  const isRight = isEqual(await subtle.encrypt(params, key, message), sealed);
  return said(isEqual(await subtle.decrypt(params, key, sealed), message) && isRight);
}

async function cbc(test: Case): Promise<string> {
  const key = await subtle.importKey("raw", test.hex("key"), "AES-CBC", false, ["encrypt", "decrypt"]);
  const params = { name: "AES-CBC", iv: test.hex("iv") };
  const message = test.hex("msg");
  const isRight = isEqual(await subtle.encrypt(params, key, message), test.hex("ct"));
  return said(isEqual(await subtle.decrypt(params, key, test.hex("ct")), message) && isRight);
}

/** The key that is wrapped is one of HMAC, which may have any whole number of bytes but none. */
async function wrapped(test: Case): Promise<string> {
  const key = await subtle.importKey("raw", test.hex("key"), "AES-KW", false, ["wrapKey", "unwrapKey"]);
  const of = { name: "HMAC", hash: "SHA-256" };
  const opened = await subtle.unwrapKey("raw", test.hex("ct"), key, "AES-KW", of, true, ["sign"]);
  const again = await subtle.wrapKey("raw", opened, key, "AES-KW");
  return said(
    isEqual(await subtle.exportKey("raw", opened), test.hex("msg")) && isEqual(again, test.hex("ct")),
  );
}

async function opened(test: Case): Promise<string> {
  const hash = test.text("sha");
  if (!HASHES.includes(hash) || test.text("mgfSha") !== hash) {
    return NOT_OFFERED;
  }
  const algorithm = { name: "RSA-OAEP", hash, label: test.hex("label") };
  const der = test.hex("privateKeyPkcs8");
  const key = await subtle.importKey("pkcs8", der, algorithm, false, ["decrypt"]);
  return said(isEqual(await subtle.decrypt(algorithm, key, test.hex("ct")), test.hex("msg")));
}

export async function run(): Promise<string> {
  const lines = [
    await suite("AES-CBC", aesCbc, cbc),
    await suite("AES-GCM", aesGcm, gcm),
    await suite("AES-KW", aesKw, wrapped),
    await suite("RSA-OAEP", oaep, opened),
    await suite("RSA-OAEP misc", oaepMisc, opened),
  ];
  return lines.join("\n");
}
