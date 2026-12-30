// `oauth.client` (047 FR-005).

import { OAuthClient, type OAuthOptions } from "./oauth.ts";
import { sendToProvider } from "./providers.ts";

/**
 * The client of a service that signs people in, such as Google or GitHub.
 * @example
 * ```ts
 * const github = oauth.client({
 *   provider: "github",
 *   clientId: "the id",
 *   clientSecret: "the secret",
 *   redirectUri: "https://example.com/callback",
 * });
 * ```
 */
export function client(options: OAuthOptions): OAuthClient {
  return new OAuthClient(options, sendToProvider);
}
