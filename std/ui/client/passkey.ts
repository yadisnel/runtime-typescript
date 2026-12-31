import type {
  AuthenticationResponseJSON,
  RegistrationResponseJSON,
} from "../../auth/passkey_ceremony.ts";
// `passkey` of `rt:auth` in the browser: `client` alone, since the rest of it runs on the server. `rtc-client` puts this
// module in the place of `std/auth/passkey.ts`.
import type {
  PublicKeyCredentialCreationOptionsJSON,
  PublicKeyCredentialRequestOptionsJSON,
} from "../../auth/passkey_options.ts";
import { type DomCredential, type DomCredentials, navigator } from "./dom.ts";

const ABSENT = "ERR_PASSKEY_BROWSER";

/** The ceremony under way. A browser has one at a time, and the passkeys that a field offers are one too. */
let underWay: AbortController | null = null;

function encoded(buffer: ArrayBuffer): string {
  let text = "";
  for (const byte of new Uint8Array(buffer)) {
    text += String.fromCharCode(byte);
  }
  return btoa(text).replaceAll("+", "-").replaceAll("/", "_").replaceAll("=", "");
}

function decoded(text: string): Uint8Array {
  const letters = atob(text.replaceAll("-", "+").replaceAll("_", "/"));
  return Uint8Array.from(letters, (letter) => letter.charCodeAt(0));
}

function absent(): Error {
  const error = new Error("This browser has no passkeys, or the page is not of HTTPS");
  error.code = ABSENT;
  return error;
}

/** Begins a ceremony, which ends the one before. */
async function ceremony(
  ask: (credentials: DomCredentials, signal: AbortSignal) => Promise<DomCredential | null>,
): Promise<DomCredential> {
  const { credentials } = navigator;
  if (credentials === undefined) {
    throw absent();
  }
  underWay?.abort();
  const own = new AbortController();
  underWay = own;
  try {
    const credential = await ask(credentials, own.signal);
    if (credential === null) {
      throw absent();
    }
    return credential;
  } finally {
    if (underWay === own) {
      underWay = null;
    }
  }
}

async function register(options: PublicKeyCredentialCreationOptionsJSON): Promise<
  RegistrationResponseJSON
> {
  const { id, rawId, type, response } = await ceremony((credentials, signal) =>
    credentials.create({
      publicKey: {
        ...options,
        challenge: decoded(options.challenge),
        user: { ...options.user, id: decoded(options.user.id) },
      },
      signal,
    }));
  const { clientDataJSON, attestationObject } = response;
  if (attestationObject === undefined) {
    throw absent();
  }
  return {
    id,
    rawId: encoded(rawId),
    type,
    response: {
      clientDataJSON: encoded(clientDataJSON),
      attestationObject: encoded(attestationObject),
      transports: response.getTransports?.() ?? [],
    },
  };
}

async function authenticate(options: PublicKeyCredentialRequestOptionsJSON): Promise<
  AuthenticationResponseJSON
> {
  const { mediation, ...asked } = options;
  const allowCredentials = asked.allowCredentials.map(({ type, id }) => ({
    type,
    id: decoded(id),
  }));
  const publicKey = { ...asked, challenge: decoded(asked.challenge), allowCredentials };
  const { id, rawId, type, response } = await ceremony((credentials, signal) =>
    credentials.get(
      mediation === undefined ? { publicKey, signal } : { publicKey, signal, mediation },
    ));
  const { clientDataJSON, authenticatorData, signature, userHandle } = response;
  if (authenticatorData === undefined || signature === undefined) {
    throw absent();
  }
  const answer = {
    clientDataJSON: encoded(clientDataJSON),
    authenticatorData: encoded(authenticatorData),
    signature: encoded(signature),
  };
  const hasUser = userHandle !== undefined && userHandle !== null;
  return {
    id,
    rawId: encoded(rawId),
    type,
    response: hasUser ? { ...answer, userHandle: encoded(userHandle) } : answer,
  };
}

/** What makes and uses the passkeys of who looks at the page. */
export function client(): { register: typeof register; authenticate: typeof authenticate } {
  return { register, authenticate };
}
