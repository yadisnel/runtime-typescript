// What an authenticator signs (WebAuthn Level 3, sections 6.1 and 6.5): its data, the public key of a
// credential, and the certificate of an attestation.

import { Bytes } from "../bytes/bytes.ts";
import { Reader } from "../bytes/reader.ts";
import * as ecdsa from "../crypto/ecdsa.ts";
import * as ed25519 from "../crypto/ed25519.ts";
import * as rsa from "../crypto/rsa.ts";
import { type Cbor, CborMap, readCbor } from "./cbor.ts";
import { pemOf } from "./pem.ts";
import { ed25519Key, p256Key, rsaKey } from "./public_keys.ts";

export type PasskeyAlgorithm = "ES256" | "EdDSA" | "RS256";

/** The numbers of the algorithms in COSE, in the order in which a registration asks for them. */
export const COSE_ALGORITHMS: readonly { alg: number; name: PasskeyAlgorithm }[] = [
  { alg: -7, name: "ES256" },
  { alg: -8, name: "EdDSA" },
  { alg: -257, name: "RS256" },
];

export interface PasskeyKey {
  readonly algorithm: PasskeyAlgorithm;
  readonly pem: string;
}

/** A credential that a registration makes. */
interface Attested {
  readonly aaguid: Bytes;
  readonly id: Bytes;
  readonly key: PasskeyKey;
}

export interface AuthenticatorData {
  readonly rpIdHash: Bytes;
  readonly isPresent: boolean;
  readonly isVerified: boolean;
  readonly isBackupEligible: boolean;
  readonly isBackedUp: boolean;
  readonly signCount: u32;
  readonly attested: Attested | null;
}

const HASH_SIZE: i64 = 32;
const AAGUID_SIZE: i64 = 16;
const LONGEST_ID = 1023;
const PRESENT = 0x01;
const VERIFIED = 0x04;
const BACKUP_ELIGIBLE = 0x08;
const BACKED_UP = 0x10;
const ATTESTED = 0x40;
const EXTENSIONS = 0x80;

/** The labels of a key in COSE (RFC 9052 and RFC 9053). */
const KTY = 1;
const ALG = 3;
const CRV = -1;
const X = -2;
const Y = -3;
const N = -1;
const E = -2;
/** The kinds of key of COSE, and the curves of the first two. */
const OKP = 1;
const EC2 = 2;
const RSA = 3;
const P256 = 1;
const ED25519 = 6;

function refused(message: string): SyntaxError {
  return new SyntaxError(message);
}

export function algorithmOf(alg: Cbor | undefined): PasskeyAlgorithm | null {
  return COSE_ALGORITHMS.find((one) => one.alg === alg)?.name ?? null;
}

function hexOf(key: CborMap, label: number): string {
  return key.bytes(label)?.toHex() ?? "";
}

function pemOfCose(algorithm: PasskeyAlgorithm, key: CborMap): string | null {
  const [kind, curve] = [key.get(KTY), key.get(CRV)];
  switch (algorithm) {
    case "ES256":
      return kind === EC2 && curve === P256 ? p256Key(hexOf(key, X), hexOf(key, Y)) : null;
    case "EdDSA":
      return kind === OKP && curve === ED25519 ? ed25519Key(hexOf(key, X)) : null;
    case "RS256":
      return kind === RSA ? rsaKey(hexOf(key, N), hexOf(key, E)) : null;
  }
}

function keyOf(value: Cbor): PasskeyKey {
  const algorithm = value instanceof CborMap ? algorithmOf(value.get(ALG)) : null;
  const pem = value instanceof CborMap && algorithm !== null ? pemOfCose(algorithm, value) : null;
  if (algorithm === null || pem === null) {
    throw refused("the key is not one of ES256, EdDSA or RS256");
  }
  return { algorithm, pem };
}

function attestedOf(reader: Reader): Attested {
  const aaguid = reader.bytes(AAGUID_SIZE);
  const length = reader.u16be();
  if (length > LONGEST_ID) {
    throw refused("the id of the credential is too long");
  }
  return { aaguid, id: reader.bytes(length), key: keyOf(readCbor(reader)) };
}

/** The data `bytes` of an authenticator. It throws when they are not whole or have something left. */
export function authenticatorData(bytes: Bytes): AuthenticatorData {
  const reader = new Reader(bytes);
  const rpIdHash = reader.bytes(HASH_SIZE);
  const flags = reader.u8();
  const signCount = reader.u32be();
  const attested = (flags & ATTESTED) === 0 ? null : attestedOf(reader);
  if ((flags & EXTENSIONS) !== 0 && !(readCbor(reader) instanceof CborMap)) {
    throw refused("the extensions are not a map");
  }
  if (reader.remaining !== 0) {
    throw refused("there is something after the data");
  }
  return {
    rpIdHash,
    isPresent: (flags & PRESENT) !== 0,
    isVerified: (flags & VERIFIED) !== 0,
    isBackupEligible: (flags & BACKUP_ELIGIBLE) !== 0,
    isBackedUp: (flags & BACKED_UP) !== 0,
    signCount,
    attested,
  };
}

/** Whether the key made `signature`, in the form of WebAuthn, for `message`. */
export function isSignedBy(key: PasskeyKey, message: Bytes, signature: Bytes): boolean {
  switch (key.algorithm) {
    case "ES256":
      return ecdsa.verify("p256", key.pem, message, signature);
    case "RS256":
      return rsa.verify("pkcs1-sha256", key.pem, message, signature);
    case "EdDSA":
      return ed25519.verify(rawEd25519(key.pem), message, signature);
  }
}

/** The 32 bytes at the end of an Ed25519 key in PEM that `ed25519Key` made. */
function rawEd25519(pem: string): Bytes {
  const body = pem.split("\n").slice(1, -2).join("");
  const der = Bytes.view(Uint8Array.fromBase64(body));
  return der.slice(der.length - HASH_SIZE);
}

const SEQUENCE = 0x30;
const VERSION = 0xa0;
/** Version 3, in its context tag. */
const VERSION_3 = "a003020102";
/** The unit that the subject of an attestation has (section 8.2.1), after its object identifier and its tag. */
const UNIT = /060355040b(?:0c|13)1941757468656e74696361746f72204174746573746174696f6e/;
/** `basicConstraints` of an authority. */
const AUTHORITY = /0603551d13(?:0101ff)?0405?30030101ff/;
/** The extension with the AAGUID, whose value is a text of bytes in another. */
const AAGUID_EXTENSION = "060b2b0601040182e51c010104";
const AAGUID_START = "04120410";
const AAGUID_DIGITS = 32;

/** The next value in DER: its tag, and all of it with its tag and its length. */
function nextOf(reader: Reader, source: Bytes): { tag: number; whole: Bytes; contents: Bytes } {
  const start = reader.position;
  const tag = reader.u8();
  const first = reader.u8();
  let length: i64 = first;
  if (first === 0x81) {
    length = reader.u8();
  } else if (first === 0x82) {
    length = reader.u16be();
  } else if (first >= 0x80) {
    throw refused("a length of DER that no certificate has");
  }
  const contents = reader.bytes(length);
  return { tag, whole: source.slice(start, reader.position), contents };
}

/** The public key in PEM of an attestation certificate; it throws for one that is not as WebAuthn asks. */
export function certificateKey(certificate: Bytes, aaguid: Bytes): string {
  const outer = nextOf(new Reader(certificate), certificate).contents;
  const body = nextOf(new Reader(outer), outer).contents;
  const reader = new Reader(body);
  const version = nextOf(reader, body);
  // The serial number, the algorithm, the issuer and the validity.
  for (const _ of [0, 1, 2, 3]) {
    nextOf(reader, body);
  }
  const subject = nextOf(reader, body).whole.toHex();
  const key = nextOf(reader, body);
  const extensions = body.slice(reader.position).toHex();
  const isOfAttestation =
    version.tag === VERSION &&
    version.whole.toHex() === VERSION_3 &&
    UNIT.test(subject) &&
    !AUTHORITY.test(extensions) &&
    key.tag === SEQUENCE;
  if (!isOfAttestation || !hasAaguid(extensions, aaguid.toHex())) {
    throw refused("the certificate is not one of an attestation");
  }
  return pemOf(key.whole.toHex());
}

/** Whether the certificate is of the model `aaguid`, or does not say of which it is. */
function hasAaguid(extensions: string, aaguid: string): boolean {
  const at = extensions.indexOf(AAGUID_EXTENSION);
  if (at < 0) {
    return true;
  }
  const value = extensions.slice(at + AAGUID_EXTENSION.length);
  return value.startsWith(AAGUID_START) &&
    value.slice(AAGUID_START.length, AAGUID_START.length + AAGUID_DIGITS) === aaguid;
}
