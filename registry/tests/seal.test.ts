import { Bytes } from "rt:bytes";
import { sign } from "rt:crypto";
import { base64 } from "rt:encoding";
import { expect, test } from "rt:test";
import { Timestamp } from "rt:time";

import {
  checksumOf,
  compiledSeal,
  compiledText,
  envelopeOf,
  instant,
  preAuthentication,
  type Sealed,
  sealOf,
  signedText,
  type Signer,
  signerId,
} from "../src/lib/seal.ts";

const EMPTY = "sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

const SEALED: Sealed = {
  name: "@a/dates",
  version: "1.0.0",
  checksum: "sha256:00",
  published: "2026-12-29T10:00:00Z",
  provenance: "verified",
};

function signer(): Signer {
  const { publicKey, secretKey } = sign.ed25519.generate();
  return { id: signerId(publicKey), publicKey, secretKey };
}

test("a version is signed as rt checks it", () => {
  // The text of `crates/rt-pkg/src/verify.rs`.
  expect(signedText(SEALED)).toBe(
    "rt-registry-v1\n@a/dates\n1.0.0\nsha256:00\n2026-12-29T10:00:00Z\nverified\n",
  );
  const key = signer();
  const { key: id, value } = sealOf(key, SEALED);
  expect(id).toBe(key.id);
  const signature = base64.decode(value);
  expect(sign.ed25519.verify(key.publicKey, signedText(SEALED), signature)).toBe(true);
  const other = signedText({ ...SEALED, provenance: "unverified" });
  expect(sign.ed25519.verify(key.publicKey, other, signature)).toBe(false);
});

test("an IR is signed as rt checks it", () => {
  const compiled = {
    name: "@a/dates",
    version: "1.0.0",
    source: "sha256:00",
    target: "linux-x64",
    toolchain: "1.0.0",
    checksum: "sha256:01",
    built: "2026-12-29T10:00:00Z",
  };
  // The text of `crates/rt-pkg/src/verify.rs`.
  expect(compiledText(compiled)).toBe(
    "rt-registry-ir-v1\n@a/dates\n1.0.0\nsha256:00\nlinux-x64\n1.0.0\nsha256:01\n2026-12-29T10:00:00Z\n",
  );
  const key = signer();
  const [id, built, value = ""] = compiledSeal(key, compiled).split(" ");
  expect([id, built]).toEqual([key.id, compiled.built]);
  expect(sign.ed25519.verify(key.publicKey, compiledText(compiled), base64.decode(value))).toBe(
    true,
  );
});

test("the identifier of a key is the start of its hash", () => {
  expect(signerId(Bytes.empty())).toBe(`ed25519:${EMPTY.slice(7, 39)}`);
  expect(checksumOf(Bytes.empty())).toBe(EMPTY);
});

test("an instant has no fractions of a second", () => {
  expect(instant(Timestamp.parse("2026-12-29T10:00:00.987654Z"))).toBe("2026-12-29T10:00:00Z");
});

test("an envelope covers the type and the payload with their lengths", () => {
  // The example of the specification of DSSE v1.
  const example = preAuthentication("http://example.com/HelloWorld", Bytes.from("hello world"));
  expect(example.toText()).toBe("DSSEv1 29 http://example.com/HelloWorld 11 hello world");
  const key = signer();
  const { payload, payloadType, signatures } = envelopeOf(key, "{\"a\":\"ñ\"}");
  const [signature] = signatures;
  expect(signature?.keyid).toBe(key.id);
  const covered = preAuthentication(payloadType, base64.decode(payload));
  expect(covered.toText()).toBe("DSSEv1 28 application/vnd.in-toto+json 10 {\"a\":\"ñ\"}");
  expect(sign.ed25519.verify(key.publicKey, covered, base64.decode(signature?.sig ?? ""))).toBe(
    true,
  );
});
