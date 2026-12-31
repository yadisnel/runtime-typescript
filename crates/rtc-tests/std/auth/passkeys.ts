// @data: vectors crates/rtc-tests/std/auth/webauthn.json
// @std: auth/cbor
// @std: auth/passkey_ceremony
// @std: auth/public_keys
// The ceremonies of the passkeys with the test vectors of WebAuthn Level 3, section 16, and with what each check
// refuses. The formats and the algorithms that `passkey` does not have are refused, and so is a page in a frame.
import { Bytes, Reader } from "rt:bytes";
import { hash, sign } from "rt:crypto";
import { validate } from "rt:validate";

import { CborMap, readCbor } from "rt:auth/cbor";
import { authenticated, type Expected, PasskeyError, registered, type StoredCredential } from "rt:auth/passkey_ceremony";
import { ed25519Key } from "rt:auth/public_keys";
import { text } from "./vectors.ts";

interface Vector {
  name: string;
  id: string;
  registration: { challenge: string; clientDataJSON: string; attestationObject: string };
  authentication: { challenge: string; clientDataJSON: string; authenticatorData: string; signature: string };
}

const vectors = validate<Vector[]>(JSON.parse(text));
const lines: string[] = [];

function show<T>(name: string, value: T): void {
  lines.push(`${name}: ${String(value)}`);
}

function bytesOf(encoded: string): Bytes {
  return Bytes.from(Uint8Array.fromBase64(encoded, { alphabet: "base64url" }));
}

function expected(challenge: string): Expected {
  return { challenge: bytesOf(challenge), rpId: "example.org", origin: "https://example.org", isVerificationRequired: false };
}

function register(vector: Vector, id: string = vector.id): StoredCredential {
  const { challenge, clientDataJSON, attestationObject } = vector.registration;
  const answer = { id, rawId: id, type: "public-key", response: { clientDataJSON, attestationObject } };
  return registered(answer, expected(challenge));
}

function signIn(vector: Vector, credential: StoredCredential, expects = expected(vector.authentication.challenge)): u32 {
  const { clientDataJSON, authenticatorData, signature } = vector.authentication;
  const answer = {
    id: vector.id,
    rawId: vector.id,
    type: "public-key",
    response: { clientDataJSON, authenticatorData, signature },
  };
  return authenticated(answer, credential, expects).newSignCount;
}

function outcome(action: () => string): string {
  try {
    return action();
  } catch (error) {
    return error instanceof PasskeyError ? error.code : `other ${String(error)}`;
  }
}

function official(): void {
  for (const vector of vectors) {
    show(vector.name, outcome(() => {
      const credential = register(vector);
      signIn(vector, credential);
      return `${credential.algorithm}, signed in`;
    }));
  }
}

/** The vector whose name starts so. */
function named(start: string): Vector {
  const found = vectors.find((vector) => vector.name.startsWith(start));
  if (found === undefined) {
    throw new Error(start);
  }
  return found;
}

/** `encoded` with its last byte changed. */
function changed(encoded: string): string {
  const bytes = bytesOf(encoded).toHex();
  const last = bytes.endsWith("00") ? "01" : "00";
  return Bytes.from(Uint8Array.fromHex(bytes.slice(0, -2) + last)).toBase64(true);
}

function withObject(vector: Vector, attestationObject: string): Vector {
  return { ...vector, registration: { ...vector.registration, attestationObject } };
}

function refused(): void {
  const vector = named("ES256 Credential with No Attestation");
  const credential = register(vector);
  const good = expected(vector.authentication.challenge);
  const tried = (expects: Expected): string => outcome(() => String(signIn(vector, credential, expects)));
  show("another challenge", tried({ ...good, challenge: Bytes.from("another") }));
  show("another origin", tried({ ...good, origin: "https://example.org.evil.example" }));
  show("another site", tried({ ...good, rpId: "evil.example" }));
  show("no verification", tried({ ...good, isVerificationRequired: true }));
  const { challenge, clientDataJSON } = vector.registration;
  const swapped = { ...vector, authentication: { ...vector.authentication, challenge, clientDataJSON } };
  show("the type of the other ceremony", outcome(() => String(signIn(swapped, credential))));
  show("another id", outcome(() => register(vector, "AAAA").algorithm));
  const object = vector.registration.attestationObject;
  const cut = bytesOf(object).slice(0, 150).toBase64(true);
  show("cut", outcome(() => register(withObject(vector, cut)).algorithm));
  // A longer `authData`, of 165 bytes instead of 164.
  const longer = bytesOf(object).toHex().replace("617574684461746158a4", "617574684461746158a5");
  const after = Bytes.from(Uint8Array.fromHex(`${longer}00`)).toBase64(true);
  show("something after", outcome(() => register(withObject(vector, after)).algorithm));
  // The key says its kind with the text "2" instead of the number, so `authData` is a byte longer.
  const worded = longer.replace("a5010203262001", "a501613203262001");
  const text = Bytes.from(Uint8Array.fromHex(worded)).toBase64(true);
  show("the kind of key as a text", outcome(() => register(withObject(vector, text)).algorithm));
  show("not base64url", outcome(() => register(withObject(vector, "a+/=")).algorithm));
}

function forged(): void {
  const self = named("ES256 Credential with Self Attestation");
  const statement = bytesOf(self.registration.attestationObject).toHex();
  // The first bytes of the message of the browser are signed too: an authenticator that signed another one.
  const other = { ...self.registration, attestationObject: withSignatureChanged(statement) };
  show("another attestation signature", outcome(() => register({ ...self, registration: other }).algorithm));
  const vector = named("ES256 Credential with No Attestation");
  const credential = register(vector);
  const signature = changed(vector.authentication.signature);
  const wrong = { ...vector, authentication: { ...vector.authentication, signature } };
  show("another signature", outcome(() => String(signIn(wrong, credential))));
  const { publicKey } = register(self);
  show("another key", outcome(() => String(signIn(vector, { ...credential, publicKey }))));
}

/** The attestation with the last byte of its signature changed: the one before the `authData` text. */
function withSignatureChanged(hex: string): string {
  const at = hex.indexOf("686175746844617461");
  const last = hex.slice(at - 2, at) === "00" ? "01" : "00";
  return Bytes.from(Uint8Array.fromHex(hex.slice(0, at - 2) + last + hex.slice(at))).toBase64(true);
}

/** A passkey of the test, which counts. */
function counted(): void {
  const pair = sign.ed25519.generate();
  const challenge = Bytes.from("a challenge of the test");
  const client = Bytes.from(JSON.stringify({
    type: "webauthn.get",
    challenge: challenge.toBase64(true),
    origin: "https://example.org",
  }));
  const data = Bytes.concat([hash.sha256("example.org"), Bytes.from([5, 0, 0, 0, 9])]);
  const signature = sign.ed25519.sign(pair.secretKey, Bytes.concat([data, hash.sha256(client)]));
  const answer = {
    id: "AAAA",
    rawId: "AAAA",
    type: "public-key",
    response: {
      clientDataJSON: client.toBase64(true),
      authenticatorData: data.toBase64(true),
      signature: signature.toBase64(true),
    },
  };
  const credential: StoredCredential = {
    id: Bytes.from([0, 0, 0]),
    algorithm: "EdDSA",
    publicKey: ed25519Key(pair.publicKey.toHex()) ?? "",
    signCount: 8,
    aaguid: "",
    transports: [],
    isBackupEligible: false,
    isBackedUp: false,
  };
  const expects = { ...expected(""), challenge, isVerificationRequired: true };
  const tried = (changes: Partial<StoredCredential>): string =>
    outcome(() => String(authenticated(answer, { ...credential, ...changes }, expects).newSignCount));
  show("a counter that goes on", tried({}));
  show("a counter that stays", tried({ signCount: 9 }));
  show("a copy that was not possible", tried({ isBackupEligible: true }));
}

function cborOf(hex: string): ReturnType<typeof readCbor> {
  return readCbor(new Reader(Bytes.from(Uint8Array.fromHex(hex))));
}

/** The examples of RFC 8949, appendix A, and what an authenticator does not write. */
function cbor(): void {
  const numbers = ["00", "17", "1818", "1a00010000", "20", "390100"];
  show("numbers", numbers.map((hex) => String(cborOf(hex))).join(" "));
  const map = cborOf("a26161016162820203");
  const list = map instanceof CborMap ? map.get("b") : null;
  show("a map", `a ${Array.isArray(list) ? list.map((one) => String(one)).join(" ") : "none"}`);
  const bad = [
    "", "18", "1b0000000000000001", "1f", "42aa", "5f41aaff", "81", "9a7fffffff", "a2010101", "a201010102", "c100",
    "818181818181818181",
  ];
  let count = 0;
  for (const hex of bad) {
    try {
      cborOf(hex);
      lines.push(`taken ${hex}`);
    } catch {
      count += 1;
    }
  }
  show("bad CBOR", `${count} of ${bad.length}`);
}

export function run(): string {
  official();
  refused();
  forged();
  counted();
  cbor();
  return lines.join("\n");
}
