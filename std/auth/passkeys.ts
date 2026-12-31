// `passkey.server`: the two ceremonies of WebAuthn for the site of a program.

import type { Bytes } from "../bytes/bytes.ts";
import { bytes as randomBytes } from "../crypto/random.ts";
import { Duration } from "../time/duration.ts";
import { fromBase64Url } from "./encoding.ts";
import {
  authenticated,
  type AuthenticationResponseJSON,
  type Expected,
  PasskeyError,
  registered,
  type RegistrationResponseJSON,
  type StoredCredential,
} from "./passkey_ceremony.ts";
import { COSE_ALGORITHMS } from "./passkey_data.ts";
import type {
  AuthenticationOptions,
  PasskeyUser,
  PublicKeyCredentialCreationOptionsJSON,
  PublicKeyCredentialRequestOptionsJSON,
  RegistrationOptions,
  Requirement,
} from "./passkey_options.ts";
import { type Ceremony, Questions } from "./passkey_questions.ts";
import { type Site, siteOf } from "./passkey_site.ts";
import type { RecordServer } from "./records.ts";
import type { SessionContext, SessionIdentity } from "./session.ts";

/** What a program says of its passkeys. */
export interface PasskeyServerOptions {
  /** Where browsers find the program, such as `https://shop.example`: from its settings, never from a request. */
  origin: string;
  /** The sessions of the program. An answer is good only in the one that asked for it. */
  session: SessionIdentity;
  /** The domain of the passkeys: the host of `origin` by default, or a domain that it is in. */
  rpId?: string;
  /** What the browser shows; `rpId` by default. */
  name?: string;
  /** A server that the replicas of the program share. By default the questions are in the memory of the process. */
  store?: RecordServer;
}

const CHALLENGE_SIZE = 32;
const LONGEST_USER = 64;
const PATIENCE = Duration.minutes(5);
/** The time of a page that offers the passkeys while the person looks at it. */
const LONG_PATIENCE = Duration.hours(1);

function encoded(bytes: Bytes): string {
  return bytes.toBase64(true);
}

/**
 * The passkeys of the site of a program, which `passkey.server` gives.
 *
 * @example
 * ```ts
 * async function question(passkeys: Passkeys, ctx: SessionContext): Promise<string> {
 *   return (await passkeys.authenticationOptions(ctx)).rpId;
 * }
 * ```
 */
export class Passkeys {
  readonly #site: Site;
  readonly #questions: Questions;

  constructor(options: PasskeyServerOptions) {
    this.#site = siteOf(options);
    this.#questions = new Questions(options.session, options.store);
  }

  /** What the browser needs to make a passkey for `user`, who has just signed in or shown another factor. */
  async registrationOptions(
    ctx: SessionContext,
    user: PasskeyUser,
    options: RegistrationOptions = {},
  ): Promise<PublicKeyCredentialCreationOptionsJSON> {
    if (user.id.length < 1 || user.id.length > LONGEST_USER) {
      throw new RangeError(`The id of a user has from 1 to ${LONGEST_USER} bytes`);
    }
    const { residentKey = "required", userVerification = "required" } = options;
    const { rpId, name } = this.#site;
    return {
      rp: { id: rpId, name },
      user: { id: encoded(user.id), name: user.name, displayName: user.displayName },
      challenge: await this.#ask(ctx, "register", userVerification, PATIENCE),
      pubKeyCredParams: COSE_ALGORITHMS.map(({ alg }) => ({ type: "public-key", alg })),
      timeout: PATIENCE.totalMillis(),
      authenticatorSelection: {
        residentKey,
        requireResidentKey: residentKey === "required",
        userVerification,
      },
      attestation: "none",
    };
  }

  /** The credential of an answer to `registrationOptions`, which the program keeps with its user. */
  async verifyRegistration(ctx: SessionContext, response: RegistrationResponseJSON): Promise<
    StoredCredential
  > {
    return registered(response, await this.#expected(ctx, "register"));
  }

  /** What the browser needs to sign in with a passkey. */
  async authenticationOptions(ctx: SessionContext, options: AuthenticationOptions = {}): Promise<
    PublicKeyCredentialRequestOptionsJSON
  > {
    const { allowCredentials = [], conditional = false, userVerification = "required" } = options;
    const patience = conditional ? LONG_PATIENCE : PATIENCE;
    const request: PublicKeyCredentialRequestOptionsJSON = {
      challenge: await this.#ask(ctx, "authenticate", userVerification, patience),
      timeout: patience.totalMillis(),
      rpId: this.#site.rpId,
      allowCredentials: allowCredentials.map((id) => ({ type: "public-key", id: encoded(id) })),
      userVerification,
    };
    return conditional ? { ...request, mediation: "conditional" } : request;
  }

  /**
   * Checks an answer to `authenticationOptions` with the credential that has its `rawId`; `undefined` when the program
   * has none, whose answer spends its question as the other wrong ones do.
   */
  async verifyAuthentication(
    ctx: SessionContext,
    response: AuthenticationResponseJSON,
    credential: StoredCredential | undefined,
  ): Promise<{ newSignCount: u32; isBackedUp: boolean }> {
    const expected = await this.#expected(ctx, "authenticate");
    if (credential === undefined) {
      throw new PasskeyError("nobody has this passkey", "ERR_PASSKEY_RESPONSE");
    }
    return authenticated(response, credential, expected);
  }

  /** Notes a question, and gives its challenge. */
  async #ask(
    ctx: SessionContext,
    kind: Ceremony,
    verification: Requirement,
    patience: Duration,
  ): Promise<string> {
    const challenge = encoded(randomBytes(CHALLENGE_SIZE));
    const isVerificationRequired = verification === "required";
    await this.#questions.ask(ctx, { kind, challenge, isVerificationRequired }, patience);
    return challenge;
  }

  /** What the answer of the browser must have. */
  async #expected(ctx: SessionContext, kind: Ceremony): Promise<Expected> {
    const { challenge, isVerificationRequired } = await this.#questions.take(ctx, kind);
    const bytes = fromBase64Url(challenge);
    if (bytes === null) {
      throw new PasskeyError("the question is not of this program", "ERR_PASSKEY_CEREMONY");
    }
    const { rpId, origin } = this.#site;
    return { challenge: bytes, rpId, origin, isVerificationRequired };
  }
}
