// `passkey`: the server of the passkeys of a site, and the client that an island runs its ceremonies with.

import {
  type AuthenticationResponseJSON,
  PasskeyError,
  type RegistrationResponseJSON,
} from "./passkey_ceremony.ts";
import type {
  PublicKeyCredentialCreationOptionsJSON,
  PublicKeyCredentialRequestOptionsJSON,
} from "./passkey_options.ts";
import { Passkeys, type PasskeyServerOptions } from "./passkeys.ts";

/** What an island makes and uses the passkeys of a person with. */
export interface PasskeyClient {
  register(options: PublicKeyCredentialCreationOptionsJSON): Promise<RegistrationResponseJSON>;
  authenticate(options: PublicKeyCredentialRequestOptionsJSON): Promise<AuthenticationResponseJSON>;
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
 * The passkeys of the site of a program. In a constant of a module, an `origin` that is wrong or empty stops the program
 * when it starts.
 *
 * @example
 * ```ts
 * import { type Passkeys, session } from "rt:auth";
 *
 * const sessions = session<{ userId: string }>();
 *
 * export function passkeysOf(origin: string): Passkeys {
 *   return passkey.server({ origin, session: sessions });
 * }
 * ```
 */
export function server(options: PasskeyServerOptions): Passkeys {
  return new Passkeys(options);
}
