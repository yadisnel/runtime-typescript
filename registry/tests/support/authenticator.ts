// A device with one passkey, which signs with Ed25519 as those of WebAuthn do.
import type { AuthenticationResponseJSON, RegistrationResponseJSON } from "rt:auth";
import { Bytes } from "rt:bytes";
import { hash, random, sign } from "rt:crypto";

const SITE = "registry.test";
/** Somebody is there and has shown who they are. */
const VERIFIED = 0x05;
const HAS_KEY = 0x40;
/** A key in COSE before its bytes: OKP, EdDSA, Ed25519 and `x`. */
const KEY_HEAD = "a4010103272006215820";
/** An attestation in CBOR without a statement, before the bytes of its data. */
const ATTESTATION_HEAD = "a363666d74646e6f6e656761747453746d74a068617574684461746158";
const ID_LENGTH = 20;
const MODEL_LENGTH = 16;

interface Habits {
  /** The site of the page that asks for the passkey. */
  site?: string;
  /** Whether it says how many times it has signed. The passkeys of many devices do not. */
  isCounting?: boolean;
}

export class Authenticator {
  readonly #pair = sign.ed25519.generate();
  readonly #id = random.bytes(ID_LENGTH);
  readonly #site: string;
  readonly #isCounting: boolean;
  /** How many times it has signed. */
  count = 0;

  constructor({ site = SITE, isCounting = true }: Habits = {}) {
    this.#site = site;
    this.#isCounting = isCounting;
  }

  #clientData(type: string, challenge: string): Bytes {
    return Bytes.from(JSON.stringify({ type, challenge, origin: `https://${this.#site}` }));
  }

  #data(flags: number, rest: Bytes): Bytes {
    this.count += this.#isCounting ? 1 : 0;
    const head = Bytes.from(Uint8Array.of(flags, 0, 0, 0, this.count));
    return Bytes.concat([hash.sha256(this.#site), head, rest]);
  }

  /** Makes the passkey that a site asks for with `challenge`. */
  register(challenge: string): RegistrationResponseJSON {
    const data = this.#data(
      VERIFIED | HAS_KEY,
      Bytes.concat([
        Bytes.from(new Uint8Array(MODEL_LENGTH)),
        Bytes.from(Uint8Array.of(0, ID_LENGTH)),
        this.#id,
        Bytes.from(Uint8Array.fromHex(KEY_HEAD)),
        this.#pair.publicKey,
      ]),
    );
    const attestation = Bytes.concat([
      Bytes.from(Uint8Array.fromHex(ATTESTATION_HEAD)),
      Bytes.from(Uint8Array.of(Number(data.length))),
      data,
    ]);
    const id = this.#id.toBase64(true);
    return {
      id,
      rawId: id,
      type: "public-key",
      response: {
        clientDataJSON: this.#clientData("webauthn.create", challenge).toBase64(true),
        attestationObject: attestation.toBase64(true),
      },
    };
  }

  /** Signs what a site asks for with `challenge`. */
  authenticate(challenge: string): AuthenticationResponseJSON {
    const client = this.#clientData("webauthn.get", challenge);
    const data = this.#data(VERIFIED, Bytes.empty());
    const signed = Bytes.concat([data, hash.sha256(client)]);
    const id = this.#id.toBase64(true);
    return {
      id,
      rawId: id,
      type: "public-key",
      response: {
        clientDataJSON: client.toBase64(true),
        authenticatorData: data.toBase64(true),
        signature: sign.ed25519.sign(this.#pair.secretKey, signed).toBase64(true),
      },
    };
  }
}
