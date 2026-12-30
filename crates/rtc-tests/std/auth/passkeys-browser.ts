// @data: recorded crates/rtc-tests/std/auth/chromium.json
// @std: auth/passkey_ceremony
// The ceremonies of the passkeys (047 T009) with what Chromium 159 answered for its virtual authenticators, as `toJSON` of
// each credential gives it to the server: one of the device, one with RSA, one whose key is in other devices too, and one of
// USB that does not verify the person.
import { Bytes } from "rt:bytes";
import { validate } from "rt:validate";

import {
  authenticated,
  type AuthenticationResponseJSON,
  type Expected,
  PasskeyError,
  registered,
  type RegistrationResponseJSON,
} from "rt:auth/passkey_ceremony";
import { text } from "./recorded.ts";

interface Case {
  name: string;
  isVerificationRequired: boolean;
  creation: string;
  request: string;
  registration: RegistrationResponseJSON;
  first: AuthenticationResponseJSON;
  second: AuthenticationResponseJSON;
}

interface Recorded {
  origin: string;
  cases: Case[];
}

function outcome(action: () => string): string {
  try {
    return action();
  } catch (error) {
    return error instanceof PasskeyError ? error.code : `other ${String(error)}`;
  }
}

export function run(): string {
  const { origin, cases } = validate<Recorded>(JSON.parse(text));
  const lines: string[] = [];
  for (const { name, isVerificationRequired, creation, request, registration, first, second } of cases) {
    const expected = (challenge: string, isStrict = isVerificationRequired): Expected => ({
      challenge: Bytes.from(Uint8Array.fromBase64(challenge, { alphabet: "base64url" })),
      rpId: "localhost",
      origin,
      isVerificationRequired: isStrict,
    });
    const credential = registered(registration, expected(creation));
    const { algorithm, transports, signCount, isBackupEligible, isBackedUp } = credential;
    lines.push(`${name}: ${algorithm} ${transports.join(" ")} ${signCount} ${isBackupEligible} ${isBackedUp}`);
    const one = authenticated(first, credential, expected(request));
    const known = { ...credential, signCount: one.newSignCount };
    const two = authenticated(second, known, expected(request));
    lines.push(`signed in: ${one.newSignCount} ${two.newSignCount} ${two.isBackedUp}`);
    const after = { ...credential, signCount: two.newSignCount };
    lines.push(`the first one again: ${outcome(() => String(authenticated(first, after, expected(request)).newSignCount))}`);
    lines.push(`another challenge: ${outcome(() => String(authenticated(second, known, expected(creation)).newSignCount))}`);
    lines.push(`verified: ${outcome(() => String(authenticated(second, known, expected(request, true)).newSignCount))}`);
  }
  return lines.join("\n");
}
