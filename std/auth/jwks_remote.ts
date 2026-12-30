// `jwks.remote` (047 FR-004).

import { Duration } from "../time/duration.ts";
import { KeyCache } from "./jwks.ts";
import type { JwksSource } from "./jwt.ts";
import { sendToProvider } from "./providers.ts";

const TTL = Duration.hours(1);
const OK = 200;

async function loaded(url: string): Promise<string> {
  const { status, text } = await sendToProvider({ url, headers: [["accept", "application/json"]] });
  if (status !== OK) {
    throw new Error(`the issuer answers with the status ${status}`);
  }
  return text;
}

/**
 * The keys of an issuer, which come with the first token.
 * @example
 * ```ts
 * const issuer = jwks.remote("https://accounts.example.com/.well-known/jwks.json");
 * async function check(token: string): Promise<string | undefined> {
 *   const claims = await jwt.verify<object>(token, issuer, { audience: "shop" });
 *   return claims.sub;
 * }
 * ```
 */
export function remote(url: string, options: { cacheTtl?: Duration } = {}): JwksSource {
  return new KeyCache(url, (options.cacheTtl ?? TTL).totalMillis(), loaded);
}
