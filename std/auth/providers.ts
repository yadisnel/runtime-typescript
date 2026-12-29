// The requests of `jwks` and of `oauth` to the providers (047), over the client of `rt:http`.

import { type HttpClient, httpClient } from "../http/client/client.ts";
import type { ProviderAnswer, ProviderRequest } from "./oauth.ts";

let shared: HttpClient | undefined;

/**
 * The client of this core. The addresses are those of the program or of an issuer that it trusts, which may be in a private
 * network. It follows no redirect, which would take a secret to another place.
 */
function client(): HttpClient {
  shared ??= httpClient({ allowPrivate: true, followRedirects: 0 });
  return shared;
}

export async function sendToProvider(request: ProviderRequest): Promise<ProviderAnswer> {
  const { url, headers, body } = request;
  const answer = body === undefined
    ? await client().get(url, { headers })
    : await client().post(url, { headers, body });
  return { status: answer.status, text: await answer.text() };
}
