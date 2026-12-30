// @environment
// The vectors of Wycheproof through `crypto.subtle`. Each line has how many cases of a file end in each
// way, and the cases whose end is not the one that the file says. The `.out` is the one of Node 24.
// @data: wycheproof crates/rtc-tests/shared/wycheproof.ts
// @data: hkdf_sha256 crates/rt-crypto/tests/data/wycheproof/hkdf_sha256_test.json
// @data: hkdf_sha384 crates/rt-crypto/tests/data/wycheproof/hkdf_sha384_test.json
// @data: hkdf_sha512 crates/rt-crypto/tests/data/wycheproof/hkdf_sha512_test.json
// @data: hmac_sha1 crates/rt-crypto/tests/data/wycheproof/hmac_sha1_test.json
// @data: hmac_sha256 crates/rt-crypto/tests/data/wycheproof/hmac_sha256_test.json
// @data: hmac_sha384 crates/rt-crypto/tests/data/wycheproof/hmac_sha384_test.json
// @data: hmac_sha512 crates/rt-crypto/tests/data/wycheproof/hmac_sha512_test.json
// @data: pbkdf2_sha1 crates/rt-crypto/tests/data/wycheproof/pbkdf2_hmacsha1_test.json
// @data: pbkdf2_sha256 crates/rt-crypto/tests/data/wycheproof/pbkdf2_hmacsha256_test.json
// @data: pbkdf2_sha512 crates/rt-crypto/tests/data/wycheproof/pbkdf2_hmacsha512_test.json
// @filename: main.ts
import { text as hkdfSha256 } from "./hkdf_sha256.ts";
import { text as hkdfSha384 } from "./hkdf_sha384.ts";
import { text as hkdfSha512 } from "./hkdf_sha512.ts";
import { text as hmacSha1 } from "./hmac_sha1.ts";
import { text as hmacSha256 } from "./hmac_sha256.ts";
import { text as hmacSha384 } from "./hmac_sha384.ts";
import { text as hmacSha512 } from "./hmac_sha512.ts";
import { text as pbkdf2Sha1 } from "./pbkdf2_sha1.ts";
import { text as pbkdf2Sha256 } from "./pbkdf2_sha256.ts";
import { text as pbkdf2Sha512 } from "./pbkdf2_sha512.ts";
import { type Case, isEqual, said, suite, TOO_LONG } from "./wycheproof.ts";

const { subtle } = crypto;
/** One case of PBKDF2 has 16 777 216, which take minutes in a build of development; the tests of `rt-crypto` run it. */
const MOST_ITERATIONS = 100_000;

function mac(hash: string): (test: Case) => Promise<string> {
  return async (test) => {
    const of = { name: "HMAC", hash };
    const key = await subtle.importKey("raw", test.hex("key"), of, false, ["sign", "verify"]);
    const [message, tag] = [test.hex("msg"), test.hex("tag")];
    const whole = await subtle.sign("HMAC", key, message);
    const isSame = isEqual(whole.slice(0, tag.length), tag);
    // `verify` takes whole codes only, so a case with a cut one compares its start.
    const isWhole = tag.length === whole.byteLength;
    if (await subtle.verify("HMAC", key, tag, message) !== (isSame && isWhole)) {
      return "the two functions do not agree";
    }
    return said(isSame);
  };
}

function extracted(hash: string): (test: Case) => Promise<string> {
  return async (test) => {
    const key = await subtle.importKey("raw", test.hex("ikm"), "HKDF", false, ["deriveBits"]);
    const params = { name: "HKDF", hash, salt: test.hex("salt"), info: test.hex("info") };
    const bits = await subtle.deriveBits(params, key, test.number("size") * 8);
    return said(isEqual(bits, test.hex("okm")));
  };
}

function stretched(hash: string): (test: Case) => Promise<string> {
  return async (test) => {
    const key = await subtle.importKey("raw", test.hex("password"), "PBKDF2", false, ["deriveBits"]);
    const iterations = test.number("iterationCount");
    if (iterations > MOST_ITERATIONS) {
      return TOO_LONG;
    }
    const params = { name: "PBKDF2", hash, salt: test.hex("salt"), iterations };
    return said(isEqual(await subtle.deriveBits(params, key, test.number("dkLen") * 8), test.hex("dk")));
  };
}

export async function run(): Promise<string> {
  const lines = [
    await suite("HMAC SHA-1", hmacSha1, mac("SHA-1")),
    await suite("HMAC SHA-256", hmacSha256, mac("SHA-256")),
    await suite("HMAC SHA-384", hmacSha384, mac("SHA-384")),
    await suite("HMAC SHA-512", hmacSha512, mac("SHA-512")),
    await suite("HKDF SHA-256", hkdfSha256, extracted("SHA-256")),
    await suite("HKDF SHA-384", hkdfSha384, extracted("SHA-384")),
    await suite("HKDF SHA-512", hkdfSha512, extracted("SHA-512")),
    await suite("PBKDF2 SHA-1", pbkdf2Sha1, stretched("SHA-1")),
    await suite("PBKDF2 SHA-256", pbkdf2Sha256, stretched("SHA-256")),
    await suite("PBKDF2 SHA-512", pbkdf2Sha512, stretched("SHA-512")),
  ];
  return lines.join("\n");
}
