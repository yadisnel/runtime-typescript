// @environment
// The vectors of Wycheproof through `crypto.subtle`. Each line has how many cases of a file end in each
// way, and the cases whose end is not the one that the file says. The `.out` is the one of Node 24.
// @data: wycheproof crates/rtc-tests/shared/wycheproof.ts
// @data: ecdsa_p256_sha256 crates/rt-crypto/tests/data/wycheproof/ecdsa_secp256r1_sha256_p1363_test.json
// @data: ecdsa_p256_sha512 crates/rt-crypto/tests/data/wycheproof/ecdsa_secp256r1_sha512_p1363_test.json
// @data: ecdsa_p384_sha384 crates/rt-crypto/tests/data/wycheproof/ecdsa_secp384r1_sha384_p1363_test.json
// @data: ecdsa_p384_sha512 crates/rt-crypto/tests/data/wycheproof/ecdsa_secp384r1_sha512_p1363_test.json
// @data: ed25519 crates/rt-crypto/tests/data/wycheproof/ed25519_test.json
// @data: rsa_pkcs1 crates/rt-crypto/tests/data/wycheproof/rsa_signature_2048_sha256_test.json
// @data: rsa_pss crates/rt-crypto/tests/data/wycheproof/rsa_pss_2048_sha256_mgf1_32_test.json
// @data: rsa_pss_misc crates/rt-crypto/tests/data/wycheproof/rsa_pss_misc_test.json
// @filename: main.ts
import { text as ecdsaP256Sha256 } from "./ecdsa_p256_sha256.ts";
import { text as ecdsaP256Sha512 } from "./ecdsa_p256_sha512.ts";
import { text as ecdsaP384Sha384 } from "./ecdsa_p384_sha384.ts";
import { text as ecdsaP384Sha512 } from "./ecdsa_p384_sha512.ts";
import { text as ed25519 } from "./ed25519.ts";
import { text as rsaPkcs1 } from "./rsa_pkcs1.ts";
import { text as rsaPss } from "./rsa_pss.ts";
import { text as rsaPssMisc } from "./rsa_pss_misc.ts";
import { type Case, NOT_OFFERED, said, suite } from "./wycheproof.ts";

const { subtle } = crypto;
const HASHES = ["SHA-1", "SHA-256", "SHA-384", "SHA-512"];

/** The cases of a signature, whose key is in the group as the DER of an `spki`. */
function signature(
  algorithm: { name: string; hash?: string; namedCurve?: string },
): (test: Case) => Promise<string> {
  return async (test) => {
    const key = await subtle.importKey("spki", test.hex("publicKeyDer"), algorithm, true, ["verify"]);
    return said(await subtle.verify(algorithm, key, test.hex("sig"), test.hex("msg")));
  };
}

async function pss(test: Case): Promise<string> {
  const hash = test.text("sha");
  if (!HASHES.includes(hash) || test.text("mgfSha") !== hash) {
    return NOT_OFFERED;
  }
  const algorithm = { name: "RSA-PSS", hash, saltLength: test.number("sLen") };
  const key = await subtle.importKey("spki", test.hex("publicKeyDer"), algorithm, true, ["verify"]);
  return said(await subtle.verify(algorithm, key, test.hex("sig"), test.hex("msg")));
}

function ecdsa(namedCurve: string, hash: string): (test: Case) => Promise<string> {
  return signature({ name: "ECDSA", hash, namedCurve });
}

export async function run(): Promise<string> {
  const lines = [
    await suite("ECDSA P-256 SHA-256", ecdsaP256Sha256, ecdsa("P-256", "SHA-256")),
    await suite("ECDSA P-256 SHA-512", ecdsaP256Sha512, ecdsa("P-256", "SHA-512")),
    await suite("ECDSA P-384 SHA-384", ecdsaP384Sha384, ecdsa("P-384", "SHA-384")),
    await suite("ECDSA P-384 SHA-512", ecdsaP384Sha512, ecdsa("P-384", "SHA-512")),
    await suite("Ed25519", ed25519, signature({ name: "Ed25519" })),
    await suite("RSASSA-PKCS1-v1_5", rsaPkcs1, signature({ name: "RSASSA-PKCS1-v1_5", hash: "SHA-256" })),
    await suite("RSA-PSS", rsaPss, pss),
    await suite("RSA-PSS misc", rsaPssMisc, pss),
  ];
  return lines.join("\n");
}
