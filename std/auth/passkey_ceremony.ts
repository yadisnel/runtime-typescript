// The two ceremonies of `passkey` (WebAuthn Level 3, sections 7.1 and 7.2), without the request: what the
// browser is asked for, and the checks of its answer.

import { Bytes, constantTimeEquals } from "../bytes/bytes.ts";
import { Reader } from "../bytes/reader.ts";
import { sha256 } from "../crypto/hash.ts";
import { is } from "../validate/mod.ts";
import { CborMap, readCbor } from "./cbor.ts";
import { fromBase64Url } from "./encoding.ts";
import {
  algorithmOf,
  type AuthenticatorData,
  authenticatorData,
  certificateKey,
  isSignedBy,
  type PasskeyAlgorithm,
  type PasskeyKey,
} from "./passkey_data.ts";

type PasskeyErrorCode =
  | "ERR_PASSKEY_RESPONSE"
  | "ERR_PASSKEY_CEREMONY"
  | "ERR_PASSKEY_SIGNATURE"
  | "ERR_PASSKEY_COUNTER"
  | "ERR_PASSKEY_BROWSER"
  | "ERR_PASSKEY_ORIGIN"
  | "ERR_PASSKEY_STORE";

/**
 * The error of an answer that does not register nor sign anybody in.
 *
 * @example
 * ```ts
 * function reason(error: Error): string {
 *   return error instanceof PasskeyError ? error.code ?? "" : "another error";
 * }
 * ```
 */
export class PasskeyError extends Error {
  override code: string;

  constructor(message: string, code: PasskeyErrorCode) {
    super(message);
    this.name = "PasskeyError";
    this.code = code;
  }
}

/** What `toJSON` gives in the browser for a new passkey. */
export interface RegistrationResponseJSON {
  id: string;
  rawId: string;
  type: string;
  response: { clientDataJSON: string; attestationObject: string; transports?: string[] };
}

/** What `toJSON` gives in the browser for a passkey that somebody signs in with. */
export interface AuthenticationResponseJSON {
  id: string;
  rawId: string;
  type: string;
  response: {
    clientDataJSON: string;
    authenticatorData: string;
    signature: string;
    userHandle?: string;
  };
}

/** What the program keeps of a passkey. */
export interface StoredCredential {
  id: Bytes;
  algorithm: PasskeyAlgorithm;
  /** In PEM. */
  publicKey: string;
  signCount: u32;
  /** The model of the authenticator, in hexadecimal; zeros when it does not say it. */
  aaguid: string;
  transports: string[];
  /** Whether it may be copied to other devices, and whether it is. */
  isBackupEligible: boolean;
  isBackedUp: boolean;
}

/** What a ceremony expects of its answer. */
export interface Expected {
  readonly challenge: Bytes;
  readonly rpId: string;
  readonly origin: string;
  readonly isVerificationRequired: boolean;
}

interface ClientData {
  type: string;
  challenge: string;
  origin: string;
  crossOrigin?: boolean;
}

function malformed(): PasskeyError {
  return new PasskeyError("the answer is not one of WebAuthn", "ERR_PASSKEY_RESPONSE");
}

function unexpected(what: string): PasskeyError {
  return new PasskeyError(`${what} is not the one of this ceremony`, "ERR_PASSKEY_CEREMONY");
}

function bytesOf(text: string): Bytes {
  const bytes = fromBase64Url(text);
  if (bytes === null) {
    throw malformed();
  }
  return bytes;
}

/** What `read` gives; what it throws for a message that is not well formed becomes an error of the answer. */
function parsed<T>(read: () => T): T {
  try {
    return read();
  } catch {
    throw malformed();
  }
}

/** Checks what the browser says of the ceremony, and gives the hash that the authenticator signs. */
function clientHash(text: string, type: string, expected: Expected): Bytes {
  const bytes = bytesOf(text);
  const data: unknown = parsed(() => JSON.parse(bytes.toText(true)));
  if (!is<ClientData>(data)) {
    throw malformed();
  }
  if (data.type !== type) {
    throw unexpected("the type");
  }
  if (!constantTimeEquals(bytesOf(data.challenge), expected.challenge)) {
    throw unexpected("the challenge");
  }
  // A page of another origin that has this one in a frame could make a person press without knowing what for.
  if (data.origin !== expected.origin || data.crossOrigin === true) {
    throw unexpected("the origin");
  }
  return sha256(bytes);
}

function checkAuthenticator(data: AuthenticatorData, expected: Expected): void {
  if (!data.rpIdHash.equals(sha256(expected.rpId))) {
    throw unexpected("the site");
  }
  if (!data.isPresent || (expected.isVerificationRequired && !data.isVerified)) {
    throw new PasskeyError("the authenticator did not verify the person", "ERR_PASSKEY_CEREMONY");
  }
  if (data.isBackedUp && !data.isBackupEligible) {
    throw malformed();
  }
}

/** Checks a `packed` attestation (section 8.2): with a certificate, or with the key of the credential. */
function checkPacked(statement: CborMap, key: PasskeyKey, aaguid: Bytes, signed: Bytes): void {
  const algorithm = algorithmOf(statement.get("alg"));
  const signature = statement.bytes("sig");
  const chain = statement.get("x5c");
  if (algorithm === null || signature === null) {
    throw malformed();
  }
  let signer = key;
  if (chain !== undefined) {
    const certificate = Array.isArray(chain) ? chain[0] : null;
    if (!(certificate instanceof Bytes)) {
      throw malformed();
    }
    signer = { algorithm, pem: parsed(() => certificateKey(certificate, aaguid)) };
  }
  if (signer.algorithm !== algorithm || !isSignedBy(signer, signed, signature)) {
    throw new PasskeyError("the attestation is not signed by its key", "ERR_PASSKEY_SIGNATURE");
  }
}

function checkAttestation(object: CborMap, key: PasskeyKey, aaguid: Bytes, signed: Bytes): void {
  const statement = object.get("attStmt");
  if (!(statement instanceof CborMap)) {
    throw malformed();
  }
  switch (object.get("fmt")) {
    case "none":
      if (statement.size > 0) {
        throw malformed();
      }
      return;
    case "packed":
      checkPacked(statement, key, aaguid, signed);
      return;
    default:
      throw malformed();
  }
}

/** The credential of a registration (section 7.1). */
export function registered(answer: RegistrationResponseJSON, expected: Expected): StoredCredential {
  const { clientDataJSON, attestationObject, transports } = answer.response;
  const hash = clientHash(clientDataJSON, "webauthn.create", expected);
  const object = parsed(() => readCbor(new Reader(bytesOf(attestationObject))));
  const bytes = object instanceof CborMap ? object.bytes("authData") : null;
  if (answer.type !== "public-key" || !(object instanceof CborMap) || bytes === null) {
    throw malformed();
  }
  const data = parsed(() => authenticatorData(bytes));
  checkAuthenticator(data, expected);
  const { attested } = data;
  if (attested === null || !attested.id.equals(bytesOf(answer.rawId))) {
    throw malformed();
  }
  checkAttestation(object, attested.key, attested.aaguid, Bytes.concat([bytes, hash]));
  return {
    id: attested.id,
    algorithm: attested.key.algorithm,
    publicKey: attested.key.pem,
    signCount: data.signCount,
    aaguid: attested.aaguid.toHex(),
    transports: transports ?? [],
    isBackupEligible: data.isBackupEligible,
    isBackedUp: data.isBackedUp,
  };
}

/** The new count of signatures of `credential` after an authentication (section 7.2). */
export function authenticated(
  answer: AuthenticationResponseJSON,
  credential: StoredCredential,
  expected: Expected,
): { newSignCount: u32; isBackedUp: boolean } {
  const { response } = answer;
  if (answer.type !== "public-key" || !credential.id.equals(bytesOf(answer.rawId))) {
    throw malformed();
  }
  const hash = clientHash(response.clientDataJSON, "webauthn.get", expected);
  const bytes = bytesOf(response.authenticatorData);
  const data = parsed(() => authenticatorData(bytes));
  checkAuthenticator(data, expected);
  if (data.isBackupEligible !== credential.isBackupEligible) {
    throw malformed();
  }
  const key: PasskeyKey = { algorithm: credential.algorithm, pem: credential.publicKey };
  if (!isSignedBy(key, Bytes.concat([bytes, hash]), bytesOf(response.signature))) {
    throw new PasskeyError("the passkey did not sign the answer", "ERR_PASSKEY_SIGNATURE");
  }
  // Two zeros are of an authenticator that does not count, as those that copy their keys to other devices.
  const isCounted = data.signCount > 0 || credential.signCount > 0;
  if (isCounted && data.signCount <= credential.signCount) {
    throw new PasskeyError("the passkey may have been copied", "ERR_PASSKEY_COUNTER");
  }
  return { newSignCount: data.signCount, isBackedUp: data.isBackedUp };
}
