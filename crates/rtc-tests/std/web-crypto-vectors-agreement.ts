// @environment
// The vectors of Wycheproof through `crypto.subtle`. Each line has how many cases of a file end in each
// way, and the cases whose end is not the one that the file says. The `.out` is the one of Node 24.
// @data: wycheproof crates/rtc-tests/shared/wycheproof.ts
// @data: ecdh_p256 crates/rt-crypto/tests/data/wycheproof/ecdh_secp256r1_webcrypto_test.json
// @data: x25519 crates/rt-crypto/tests/data/wycheproof/x25519_test.json
// @filename: main.ts
import { text as ecdhP256 } from "./ecdh_p256.ts";
import { bytesOf, type Case, isEqual, said, suite } from "./wycheproof.ts";
import { text as x25519 } from "./x25519.ts";

const { subtle } = crypto;
/** The DER of a private key of X25519 before its 32 bytes. */
const X25519_PRIVATE = "302e020100300506032b656e04220420";

function agreed(namedCurve: string): (test: Case) => Promise<string> {
  return async (test) => {
    const of = { name: "ECDH", namedCurve };
    const open = await subtle.importKey("jwk", test.key("public"), of, true, []);
    const own = await subtle.importKey("jwk", test.key("private"), of, false, ["deriveBits"]);
    const secret = await subtle.deriveBits({ name: "ECDH", public: open }, own, null);
    return said(isEqual(secret, test.hex("shared")));
  };
}

async function montgomery(test: Case): Promise<string> {
  const der = bytesOf(X25519_PRIVATE + test.text("private"));
  const own = await subtle.importKey("pkcs8", der, "X25519", false, ["deriveBits"]);
  const open = await subtle.importKey("raw", test.hex("public"), "X25519", true, []);
  const secret = await subtle.deriveBits({ name: "X25519", public: open }, own, null);
  return said(isEqual(secret, test.hex("shared")));
}

export async function run(): Promise<string> {
  const lines = [
    await suite("ECDH P-256", ecdhP256, agreed("P-256")),
    await suite("X25519", x25519, montgomery),
  ];
  return lines.join("\n");
}
