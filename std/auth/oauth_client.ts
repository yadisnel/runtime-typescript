// `oauth.client` (047 FR-005).

import { OAuthClient, type OAuthOptions } from "./oauth.ts";
import { sendToProvider } from "./providers.ts";

export function client(options: OAuthOptions): OAuthClient {
  return new OAuthClient(options, sendToProvider);
}
