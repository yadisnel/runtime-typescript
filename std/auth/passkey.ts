// `passkey`: the two ceremonies of WebAuthn over the request of a `Ctx`. What the server asked for waits in a
// sealed cookie, so any replica may check the answer.

import { Bytes } from "../bytes/bytes.ts";
import { bytes as randomBytes } from "../crypto/random.ts";
import { Duration } from "../time/duration.ts";
import { is } from "../validate/mod.ts";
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
import { programSealer } from "./program_sealer.ts";
import type { CookieJar } from "./session.ts";

/** What a ceremony needs of a `Ctx`. */
export interface PasskeyContext {
  readonly cookies: CookieJar;
  readonly url: URL;
}

type Requirement = "required" | "preferred";
type Kind = "register" | "authenticate";

/** Who a passkey is made for. */
export interface PasskeyUser {
  /** Up to 64 bytes that say nothing of the person: the authenticator shows them to who has it. */
  id: Bytes;
  name: string;
  displayName: string;
}

/** What `registrationOptions` asks of the authenticator. */
export interface RegistrationOptions {
  /** `required` by default, so that the person may sign in without giving a name. */
  residentKey?: Requirement;
  /** `required` by default. */
  userVerification?: Requirement;
}

/** What `authenticationOptions` asks of the browser. */
export interface AuthenticationOptions {
  /** The passkeys of who signs in. Without them the person chooses one of the site. */
  allowCredentials?: Bytes[];
  /** Whether the browser offers the passkeys in a field of the page, without a dialog. */
  conditional?: boolean;
  /** `required` by default. */
  userVerification?: Requirement;
}

/** What an island makes and uses the passkeys of a person with. */
export interface PasskeyClient {
  register(options: PublicKeyCredentialCreationOptionsJSON): Promise<RegistrationResponseJSON>;
  authenticate(options: PublicKeyCredentialRequestOptionsJSON): Promise<AuthenticationResponseJSON>;
}

interface CredentialDescriptorJSON {
  type: "public-key";
  id: string;
}

/** What `PublicKeyCredential.parseCreationOptionsFromJSON` of the browser takes. */
export interface PublicKeyCredentialCreationOptionsJSON {
  rp: { id: string; name: string };
  user: { id: string; name: string; displayName: string };
  challenge: string;
  pubKeyCredParams: { type: "public-key"; alg: number }[];
  timeout: number;
  authenticatorSelection: {
    residentKey: Requirement;
    requireResidentKey: boolean;
    userVerification: Requirement;
  };
  attestation: "none";
}

/** What `PublicKeyCredential.parseRequestOptionsFromJSON` of the browser takes. */
export interface PublicKeyCredentialRequestOptionsJSON {
  challenge: string;
  timeout: number;
  rpId: string;
  allowCredentials: CredentialDescriptorJSON[];
  userVerification: Requirement;
  /** For `navigator.credentials.get`, which has it outside of the options of the key. */
  mediation?: "conditional";
}

/** What the server asked for. */
interface Asked {
  kind: Kind;
  challenge: string;
  isVerificationRequired: boolean;
  until: number;
}

const COOKIE = "__Host-passkey";
const CHALLENGE_SIZE = 32;
const LONGEST_USER = 64;
const PATIENCE = Duration.minutes(5);
/** The time of a page that offers the passkeys while the person looks at it. */
const LONG_PATIENCE = Duration.hours(1);

const sealer = programSealer("passkey");

function encoded(bytes: Bytes): string {
  return bytes.toBase64(true);
}

/**
 * The origin that the browser says. Its passkeys only work over HTTPS and in `localhost`, and a proxy may take the TLS
 * off before the request gets here.
 */
function originOf({ hostname, host, origin }: URL): string {
  const isLocal = hostname === "localhost" || hostname.endsWith(".localhost");
  return isLocal ? origin : `https://${host}`;
}

/** Leaves in the browser what the answer must have, and gives its challenge. */
function ask(
  ctx: PasskeyContext,
  kind: Kind,
  verification: Requirement,
  patience: Duration,
): string {
  const challenge = encoded(randomBytes(CHALLENGE_SIZE));
  const until = Date.now() + patience.totalMillis();
  const asked: Asked = {
    kind,
    challenge,
    isVerificationRequired: verification === "required",
    until,
  };
  ctx.cookies.set(COOKIE, sealer().seal(JSON.stringify(asked)), { expires: new Date(until) });
  return challenge;
}

/** What the answer of the browser must have. The browser has one answer for each question. */
function expectedOf(ctx: PasskeyContext, kind: Kind): Expected {
  const cookie = ctx.cookies.get(COOKIE);
  ctx.cookies.delete(COOKIE);
  const opened = cookie === undefined ? null : sealer().open(cookie);
  const asked: unknown = opened === null ? null : JSON.parse(opened.text);
  const challenge = is<Asked>(asked) && asked.kind === kind && asked.until > Date.now()
    ? fromBase64Url(asked.challenge)
    : null;
  if (!is<Asked>(asked) || challenge === null) {
    throw new PasskeyError("the ceremony did not begin here, or it ended", "ERR_PASSKEY_CEREMONY");
  }
  return {
    challenge,
    rpId: ctx.url.hostname,
    origin: originOf(ctx.url),
    isVerificationRequired: asked.isVerificationRequired,
  };
}

function onlyInBrowser(): PasskeyError {
  return new PasskeyError("only a browser has the passkeys", "ERR_PASSKEY_BROWSER");
}

/** The client while the server renders the island. */
class ServerClient implements PasskeyClient {
  async register(_options: PublicKeyCredentialCreationOptionsJSON): Promise<
    RegistrationResponseJSON
  > {
    throw onlyInBrowser();
  }

  async authenticate(_options: PublicKeyCredentialRequestOptionsJSON): Promise<
    AuthenticationResponseJSON
  > {
    throw onlyInBrowser();
  }
}

// The browser has the one of `std/ui/client/passkey.ts`.
/**
 * What makes and uses the passkeys in the browser, for the code of an island.
 *
 * @example
 * ```ts
 * import type { PublicKeyCredentialCreationOptionsJSON, RegistrationResponseJSON } from "rt:auth";
 *
 * export function added(options: PublicKeyCredentialCreationOptionsJSON): Promise<RegistrationResponseJSON> {
 *   return passkey.client().register(options);
 * }
 * ```
 */
export function client(): PasskeyClient {
  return new ServerClient();
}

/**
 * What the browser needs to make a passkey for `user`.
 *
 * @example
 * ```ts
 * import { Bytes } from "rt:bytes";
 * import type { Ctx } from "rt:http";
 *
 * export async function GET(ctx: Ctx): Promise<Response> {
 *   const user = { id: Bytes.from("7"), name: "ada", displayName: "Ada" };
 *   return ctx.json(await passkey.registrationOptions(ctx, user));
 * }
 * ```
 */
export async function registrationOptions(
  ctx: PasskeyContext,
  user: PasskeyUser,
  options: RegistrationOptions = {},
): Promise<PublicKeyCredentialCreationOptionsJSON> {
  if (user.id.length < 1 || user.id.length > LONGEST_USER) {
    throw new RangeError(`The id of a user has from 1 to ${LONGEST_USER} bytes`);
  }
  const { residentKey = "required", userVerification = "required" } = options;
  const { hostname } = ctx.url;
  return {
    rp: { id: hostname, name: hostname },
    user: { id: encoded(user.id), name: user.name, displayName: user.displayName },
    challenge: ask(ctx, "register", userVerification, PATIENCE),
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

/**
 * The credential of an answer to `registrationOptions`, which the program keeps with its user.
 *
 * @example
 * ```ts
 * import type { Ctx } from "rt:http";
 * import type { RegistrationResponseJSON } from "rt:auth";
 *
 * export async function POST(ctx: Ctx): Promise<Response> {
 *   const answer = await ctx.body<RegistrationResponseJSON>();
 *   const credential = await passkey.verifyRegistration(ctx, answer);
 *   return ctx.json({ size: credential.id.length });
 * }
 * ```
 */
export async function verifyRegistration(
  ctx: PasskeyContext,
  response: RegistrationResponseJSON,
): Promise<StoredCredential> {
  return registered(response, expectedOf(ctx, "register"));
}

/**
 * What the browser needs to sign in with a passkey.
 *
 * @example
 * ```ts
 * import type { Ctx } from "rt:http";
 *
 * export async function GET(ctx: Ctx): Promise<Response> {
 *   return ctx.json(await passkey.authenticationOptions(ctx, { conditional: true }));
 * }
 * ```
 */
export async function authenticationOptions(
  ctx: PasskeyContext,
  options: AuthenticationOptions = {},
): Promise<PublicKeyCredentialRequestOptionsJSON> {
  const { allowCredentials = [], conditional = false, userVerification = "required" } = options;
  const patience = conditional ? LONG_PATIENCE : PATIENCE;
  const request: PublicKeyCredentialRequestOptionsJSON = {
    challenge: ask(ctx, "authenticate", userVerification, patience),
    timeout: patience.totalMillis(),
    rpId: ctx.url.hostname,
    allowCredentials: allowCredentials.map((id) => ({ type: "public-key", id: encoded(id) })),
    userVerification,
  };
  return conditional ? { ...request, mediation: "conditional" } : request;
}

/**
 * Checks an answer to `authenticationOptions` with the credential that has its `id`.
 *
 * @example
 * ```ts
 * import type { Ctx } from "rt:http";
 * import type { AuthenticationResponseJSON, StoredCredential } from "rt:auth";
 *
 * async function signIn(
 *   ctx: Ctx,
 *   answer: AuthenticationResponseJSON,
 *   credential: StoredCredential,
 * ): Promise<StoredCredential> {
 *   const { newSignCount } = await passkey.verifyAuthentication(ctx, answer, credential);
 *   return { ...credential, signCount: newSignCount };
 * }
 * ```
 */
export async function verifyAuthentication(
  ctx: PasskeyContext,
  response: AuthenticationResponseJSON,
  credential: StoredCredential,
): Promise<{ newSignCount: u32; isBackedUp: boolean }> {
  return authenticated(response, credential, expectedOf(ctx, "authenticate"));
}
