// @data: recorded crates/rtc-tests/std/auth/recorded.json
// @std: auth/jwk_set
// @std: auth/oauth_flow
// @std: auth/oauth_providers
// The four named providers (047 T003): the documents and the keys that they published on 30-12-2026, and how each one
// refused a client that it does not know. The endpoints that `oauth` has are those of the documents.
import { keysOf } from "rt:auth/jwk_set";
import { OAuthError, tokensOf } from "rt:auth/oauth_flow";
import { type Provider, providerNamed, providerOf } from "rt:auth/oauth_providers";
import { validate } from "rt:validate";

import { text } from "./recorded.ts";

interface Refusal {
  status: number;
  text: string;
}

interface Recorded {
  documents: Record<"google" | "microsoft" | "apple", string>;
  keys: Record<"google" | "microsoft" | "apple", string>;
  refusals: Record<"google" | "github" | "microsoft" | "apple", Refusal>;
}

const lines: string[] = [];

/** What a request needs of a provider: the scopes are a choice of `oauth`. */
function endpoints({ issuer, authorization, token, jwks, saysIssuer }: Provider): string {
  return [issuer, authorization, token, jwks, saysIssuer].join(" ");
}

function refusal({ status, text: body }: Refusal): string {
  try {
    return tokensOf(status, body).accessToken;
  } catch (error) {
    return error instanceof OAuthError ? `${error.code} ${error.reason}` : String(error);
  }
}

export function run(): string {
  const { documents, keys, refusals } = validate<Recorded>(JSON.parse(text));
  for (const name of ["google", "microsoft", "apple"] as const) {
    const named = providerNamed(name);
    const published = providerOf(named.issuer ?? "", documents[name]);
    lines.push(`${name}: ${published !== null && endpoints(published) === endpoints(named)}`);
    lines.push(`${name} takes the secret in the body: ${published !== null && !published.isBasic && !named.isBasic}`);
    lines.push(`${name} keys: ${keysOf(keys[name])?.length}`);
  }
  for (const name of ["google", "github", "microsoft", "apple"] as const) {
    lines.push(`${name} refuses: ${refusal(refusals[name])}`);
  }
  return lines.join("\n");
}
