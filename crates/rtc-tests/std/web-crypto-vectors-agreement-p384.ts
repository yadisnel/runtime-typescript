// @environment
// The vectors of Wycheproof through `crypto.subtle`. Each line has how many cases of a file end in each
// way, and the cases whose end is not the one that the file says. The `.out` is the one of Node 24.
// @data: wycheproof crates/rtc-tests/shared/wycheproof.ts
// @data: ecdh_p384 crates/rt-crypto/tests/data/wycheproof/ecdh_secp384r1_webcrypto_test.json
// @filename: main.ts
import { text as ecdhP384 } from "./ecdh_p384.ts";
import { type Case, isEqual, said, suite } from "./wycheproof.ts";

const { subtle } = crypto;

function agreed(namedCurve: string): (test: Case) => Promise<string> {
  return async (test) => {
    const of = { name: "ECDH", namedCurve };
    const open = await subtle.importKey("jwk", test.key("public"), of, true, []);
    const own = await subtle.importKey("jwk", test.key("private"), of, false, ["deriveBits"]);
    const secret = await subtle.deriveBits({ name: "ECDH", public: open }, own, null);
    return said(isEqual(secret, test.hex("shared")));
  };
}

export async function run(): Promise<string> {
  const lines = [
    await suite("ECDH P-384", ecdhP384, agreed("P-384")),
  ];
  return lines.join("\n");
}
