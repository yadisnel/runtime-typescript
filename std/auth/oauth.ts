// `oauth` (047): the sign-in with Google, GitHub, Microsoft, Apple or any OpenID Connect issuer.

import { is } from "../validate/mod.ts";
import { KeyCache } from "./jwks.ts";
import type { JwksSource } from "./jwt.ts";
import {
  type AuthorizeOptions,
  Flow,
  type FormRequest,
  type IdTokenClaims,
  type OAuthClientId,
  OAuthError,
  type OAuthTokens,
  tokensOf,
} from "./oauth_flow.ts";
import {
  discoveryUrl,
  isSafe,
  type OidcDiscovery,
  type Provider,
  type ProviderName,
  providerNamed,
  providerOf,
} from "./oauth_providers.ts";
import type { CookieJar } from "./session.ts";

/** A request to the provider; one with a `body` is a `POST`. */
export interface ProviderRequest {
  readonly url: string;
  readonly headers: [string, string][];
  readonly body?: string;
}

/** What a provider answers to a request of the client. */
export interface ProviderAnswer {
  readonly status: number;
  readonly text: string;
}

/** How the client reaches the provider. */
export type Send = (request: ProviderRequest) => Promise<ProviderAnswer>;

/** What a sign-in needs of a `Ctx`. */
export interface OAuthContext {
  readonly cookies: CookieJar;
  readonly url: URL;
}

/** The client of a provider: a known one by its name, or another by its OpenID Connect discovery. */
export interface OAuthOptions extends OAuthClientId {
  readonly provider: ProviderName | OidcDiscovery;
}

/** Who signed in, for a provider without ID tokens. */
export interface OAuthProfile {
  id: string;
  login?: string;
  email?: string;
  name?: string;
}

/** What a sign-in gives: the tokens and, when the provider sends them, who the user is. */
export interface SignedIn {
  tokens: OAuthTokens;
  idToken?: IdTokenClaims;
  profile?: OAuthProfile;
}

const COOKIE = "__Host-oauth";
const OK = 200;
const FOUND = 302;
/** How long the keys of a provider are good, in milliseconds. */
const KEYS_TTL = 3_600_000;

interface GitHubUser {
  id: number;
  login: string;
  email?: string | null;
  name?: string | null;
}

/** The provider with what is kept of it from one sign-in to the next. */
interface Ready {
  readonly provider: Provider;
  readonly flow: Flow;
  readonly keys: JwksSource | null;
}

/** The value of the answer `text`; null for one that is not JSON. */
function jsonOf(text: string): unknown {
  try {
    return JSON.parse(text);
  } catch {
    return null;
  }
}

function unavailable(): OAuthError {
  return new OAuthError("the provider does not answer as it should", "ERR_OAUTH_PROVIDER");
}

/**
 * Signs people in with their account of another service.
 * @example
 * ```ts
 * import type { Ctx } from "rt:http";
 * async function signIn(github: OAuthClient, ctx: Ctx): Promise<Response> {
 *   return await github.authorize(ctx);
 * }
 * ```
 */
export class OAuthClient {
  readonly #options: OAuthOptions;
  readonly #send: Send;
  #ready: Ready | null = null;

  constructor(options: OAuthOptions, send: Send) {
    this.#options = options;
    this.#send = send;
  }

  /** The redirect to the provider. */
  async authorize(ctx: OAuthContext, options: AuthorizeOptions = {}): Promise<Response> {
    const { flow } = await this.#prepared();
    const { url, sealed } = flow.begin(options);
    ctx.cookies.set(COOKIE, sealed);
    return new Response(null, { status: FOUND, headers: [["location", url]] });
  }

  /** Who signed in, at the address where the provider sends the browser back. */
  async callback(ctx: OAuthContext): Promise<SignedIn> {
    const { provider, flow, keys } = await this.#prepared();
    const sealed = ctx.cookies.get(COOKIE);
    // It is good for one time only, also when what follows fails.
    ctx.cookies.delete(COOKIE);
    const { nonce, ...request } = flow.exchange(ctx.url.searchParams, sealed);
    const tokens = await this.#tokens(request);
    if (keys !== null) {
      if (tokens.idToken === undefined) {
        throw new OAuthError("the provider gave no ID token", "ERR_OAUTH_ID_TOKEN");
      }
      return { tokens, idToken: await flow.idToken(tokens.idToken, keys, nonce) };
    }
    return provider.profile === undefined
      ? { tokens }
      : { tokens, profile: await this.#profile(provider.profile, tokens.accessToken) };
  }

  async refresh(refreshToken: string): Promise<OAuthTokens> {
    const { flow } = await this.#prepared();
    return await this.#tokens(flow.refresh(refreshToken));
  }

  async #tokens(request: FormRequest): Promise<OAuthTokens> {
    const { status, text } = await this.#send(request);
    return tokensOf(status, text);
  }

  async #text(url: string, headers: [string, string][] = []): Promise<string> {
    const { status, text } = await this.#send({
      url,
      headers: [["accept", "application/json"], ...headers],
    });
    if (status !== OK) {
      throw unavailable();
    }
    return text;
  }

  async #profile(url: string, token: string): Promise<OAuthProfile> {
    const value = jsonOf(await this.#text(url, [["authorization", `Bearer ${token}`]]));
    if (!is<GitHubUser>(value)) {
      throw unavailable();
    }
    const profile: OAuthProfile = { id: String(value.id), login: value.login };
    if (typeof value.email === "string") {
      profile.email = value.email;
    }
    if (typeof value.name === "string") {
      profile.name = value.name;
    }
    return profile;
  }

  /** The provider, whose discovery document is read the first time. */
  async #prepared(): Promise<Ready> {
    this.#ready ??= this.#made(await this.#found());
    return this.#ready;
  }

  #made(provider: Provider): Ready {
    const { jwks } = provider;
    const keys = jwks === undefined ? null : new KeyCache(jwks, KEYS_TTL, (url) => this.#text(url));
    return { provider, flow: new Flow(provider, this.#options), keys };
  }

  async #found(): Promise<Provider> {
    const { provider } = this.#options;
    if (typeof provider === "string") {
      return providerNamed(provider);
    }
    const { issuer } = provider;
    // Who may change the document in its way would sign everybody in.
    const found = isSafe(issuer)
      ? providerOf(issuer, await this.#text(discoveryUrl(issuer)))
      : null;
    if (found === null) {
      throw unavailable();
    }
    return found;
  }
}
