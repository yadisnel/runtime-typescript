// The ceremonies of the passkeys on the server, and what the page tells of them.
import {
  type AuthenticationResponseJSON,
  passkey,
  PasskeyError,
  type RegistrationResponseJSON,
  session,
  type StoredCredential,
} from "rt:auth";
import { Bytes } from "rt:bytes";
import { env } from "rt:config";
import { action, type Ctx } from "rt:http";

const passkeys = passkey.server({
  origin: env.get("ORIGIN") ?? "",
  session: session<{ userId: string }>(),
});
const credentials: StoredCredential[] = [];
const lines: string[] = [];

async function outcome(work: () => Promise<string>): Promise<string> {
  try {
    return await work();
  } catch (error) {
    if (error instanceof PasskeyError) {
      return error.code;
    }
    throw error;
  }
}

/** What the browser needs to make a passkey for a person. */
export const invite = action((ctx: Ctx, name: string) =>
  passkeys.registrationOptions(ctx, { id: Bytes.from(name), name, displayName: name }));

export const register = action((ctx: Ctx, response: RegistrationResponseJSON) =>
  outcome(async () => {
    const credential = await passkeys.verifyRegistration(ctx, response);
    credentials.push(credential);
    return `${credential.algorithm} ${credential.transports.join(" ")}`;
  }));

/** What the browser needs to sign in with the first passkey. */
export const question = action((ctx: Ctx, _: null) =>
  passkeys.authenticationOptions(ctx, {
    allowCredentials: credentials.slice(0, 1).map(({ id }) => id),
  }));

export const signIn = action((ctx: Ctx, response: AuthenticationResponseJSON) =>
  outcome(async () => {
    const id = Bytes.from(Uint8Array.fromBase64(response.rawId, { alphabet: "base64url" }));
    const at = credentials.findIndex((credential) => credential.id.equals(id));
    const credential = credentials[at];
    if (credential === undefined) {
      return "nobody";
    }
    await passkeys.verifyAuthentication(ctx, response, credential);
    return at === 0 ? "the first one" : "another one";
  }));

export const tell = action((_: Ctx, line: string) => {
  lines.push(line);
});

export function told(): string {
  return lines.join("\n");
}
