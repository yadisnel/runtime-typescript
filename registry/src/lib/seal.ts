// What the registry signs (061 FR-010): the lines of a version and those of its IR, which
// `crates/rt-pkg/src/verify.rs` makes too, and the statements of its provenance.
import { Bytes } from "rt:bytes";
import { hash, sign } from "rt:crypto";
import { base64 } from "rt:encoding";
import { Timestamp } from "rt:time";

export type Provenance = "verified" | "unverified";

/** What a version says of itself, which its signature covers. */
export interface Sealed {
  readonly name: string;
  readonly version: string;
  readonly checksum: string;
  readonly published: string;
  readonly provenance: Provenance;
}

export interface Signature {
  /** The identifier of the key. */
  readonly key: string;
  /** In base64. */
  readonly value: string;
}

/** A key that signs. */
export interface Signer {
  readonly id: string;
  readonly publicKey: Bytes;
  readonly secretKey: Bytes;
}

const FORMAT = "rt-registry-v1";
const COMPILED = "rt-registry-ir-v1";
const SIGNER = "ed25519:";
const SIGNER_DIGITS = 32;
const CHECKSUM = "sha256:";

/** The checksum of some bytes, as `rt.lock` writes it. */
export function checksumOf(bytes: Bytes): string {
  return `${CHECKSUM}${hash.sha256(bytes).toHex()}`;
}

/** The hexadecimal digits of a checksum. */
export function digestOf(checksum: string): string {
  return checksum.slice(CHECKSUM.length);
}

/** The identifier of a public key. */
export function signerId(publicKey: Bytes): string {
  return `${SIGNER}${hash.sha256(publicKey).toHex().slice(0, SIGNER_DIGITS)}`;
}

/** An instant as the registry writes it: without fractions of a second, so that its texts have the order of the time. */
export function instant(time: Timestamp): string {
  return Timestamp.fromEpochSeconds(time.epochSeconds).toString();
}

/** The lines that the signature of a version covers. */
export function signedText({ name, version, checksum, published, provenance }: Sealed): string {
  return [FORMAT, name, version, checksum, published, provenance, ""].join("\n");
}

export function sealOf(signer: Signer, sealed: Sealed): Signature {
  const value = sign.ed25519.sign(signer.secretKey, signedText(sealed));
  return { key: signer.id, value: base64.encode(value) };
}

/** The IR of a version, which its signature ties to the source that it comes from. */
interface Compiled {
  readonly name: string;
  readonly version: string;
  /** The checksum of the archive with the source. */
  readonly source: string;
  readonly target: string;
  readonly toolchain: string;
  /** The checksum of the archive with the IR. */
  readonly checksum: string;
  readonly built: string;
}

/** The lines that the signature of an IR covers. */
export function compiledText(compiled: Compiled): string {
  const { name, version, source, target, toolchain, checksum, built } = compiled;
  return [COMPILED, name, version, source, target, toolchain, checksum, built, ""].join("\n");
}

/** The field `rt-signature` of an IR: the identifier of the key, the instant and the signature in base64. */
export function compiledSeal(signer: Signer, compiled: Compiled): string {
  const value = sign.ed25519.sign(signer.secretKey, compiledText(compiled));
  return `${signer.id} ${compiled.built} ${base64.encode(value)}`;
}

/** A signed statement: the envelope of DSSE v1. */
export interface Envelope {
  readonly payloadType: string;
  readonly payload: string;
  readonly signatures: readonly { readonly keyid: string; readonly sig: string }[];
}

const STATEMENT_TYPE = "application/vnd.in-toto+json";

/** The bytes that a signature of DSSE covers: the type and the payload, each with its length in bytes. */
export function preAuthentication(type: string, payload: Bytes): Bytes {
  const head = `DSSEv1 ${Bytes.from(type).length} ${type} ${payload.length} `;
  return Bytes.concat([Bytes.from(head), payload]);
}

export function envelopeOf(signer: Signer, statement: string): Envelope {
  const payload = Bytes.from(statement);
  const signature = sign.ed25519.sign(signer.secretKey, preAuthentication(STATEMENT_TYPE, payload));
  return {
    payloadType: STATEMENT_TYPE,
    payload: base64.encode(payload),
    signatures: [{ keyid: signer.id, sig: base64.encode(signature) }],
  };
}
