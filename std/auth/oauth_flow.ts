// The sign-in with a provider, without the requests: what goes to the browser and to the provider, and the
// checks of what comes back. OAuth 2.1 with PKCE, and OpenID Connect Core 1.0.

import { Bytes, constantTimeEquals } from "../bytes/bytes.ts";
import { sha256 } from "../crypto/hash.ts";
import { token as randomToken } from "../crypto/random.ts";
import { Duration } from "../time/duration.ts";
import { is } from "../validate/mod.ts";
import { decode, type JwksSource, type JwtClaims, verify } from "./jwt.ts";
import { type Provider, TENANT } from "./oauth_providers.ts";
import { Sealer } from "./sealed.ts";

/** Why a sign-in fails. */
type OAuthErrorCode =
  | "ERR_OAUTH_STATE"
  | "ERR_OAUTH_DENIED"
  | "ERR_OAUTH_PROVIDER"
  | "ERR_OAUTH_ID_TOKEN";

/**
 * The error of a sign-in. No message has a code, a token or a secret.
 * @example
 * ```ts
 * function reasonOf(error: unknown): string {
 *   return error instanceof OAuthError ? error.reason ?? error.code : "";
 * }
 * ```
 */
export class OAuthError extends Error {
  override code: string;
  /** The `error` of the provider, such as `access_denied`. */
  readonly reason: string | undefined;

  constructor(message: string, code: OAuthErrorCode, reason?: string) {
    super(message);
    this.name = "OAuthError";
    this.code = code;
    this.reason = reason;
  }
}

/** The tokens that a provider gives. */
export interface OAuthTokens {
  accessToken: string;
  refreshToken?: string;
  expiresIn?: Duration;
  idToken?: string;
  scope?: string;
}

/** The claims of an ID token of OpenID Connect. */
export interface IdTokenClaims extends JwtClaims {
  iss: string;
  sub: string;
  aud: string | string[];
  exp: number;
  iat: number;
  nonce?: string;
  azp?: string;
  tid?: string;
  email?: string;
  email_verified?: boolean | string;
  name?: string;
  picture?: string;
}

export interface OAuthClientId {
  readonly clientId: string;
  readonly clientSecret: string;
  readonly redirectUri: string;
  readonly scopes?: string[];
}

export interface AuthorizeOptions {
  prompt?: string;
  loginHint?: string;
}

/** A request of a form to the provider. */
export interface FormRequest {
  readonly url: string;
  readonly headers: [string, string][];
  readonly body: string;
}

/** What the browser keeps, sealed, from the redirect to the return. */
interface Pending {
  state: string;
  verifier: string;
  nonce: string;
  issuer: string;
  until: number;
}

/** How long a person has to sign in, in milliseconds. */
const TIME_TO_SIGN_IN = 600_000;
const FORM = "application/x-www-form-urlencoded";

/** `text` as a form writes it (RFC 6749, appendix B), for the credentials of `Authorization`. */
function formText(text: string): string {
  return new URLSearchParams([["", text]]).toString().slice(1);
}

function isSame(one: string, other: string): boolean {
  return constantTimeEquals(Bytes.from(one), Bytes.from(other));
}

/** The issuer that a token of `tenant` has. */
function issuerFor(issuer: string, tenant: string | undefined): string {
  return issuer.replace(TENANT, tenant ?? "");
}

/** The sign-in of a client with a provider. */
export class Flow {
  readonly #provider: Provider;
  readonly #client: OAuthClientId;
  readonly #sealer: Sealer;

  constructor(provider: Provider, client: OAuthClientId) {
    this.#provider = provider;
    this.#client = client;
    this.#sealer = new Sealer([client.clientSecret], `oauth ${client.clientId}`);
  }

  /** Where the browser goes, and what it keeps until it comes back. */
  begin(options: AuthorizeOptions = {}): { url: string; sealed: string } {
    const pending: Pending = {
      state: randomToken(),
      verifier: randomToken(),
      nonce: randomToken(),
      issuer: this.#provider.issuer ?? "",
      until: Date.now() + TIME_TO_SIGN_IN,
    };
    const url = new URL(this.#provider.authorization);
    const query = url.searchParams;
    query.set("response_type", "code");
    query.set("client_id", this.#client.clientId);
    query.set("redirect_uri", this.#client.redirectUri);
    query.set("scope", (this.#client.scopes ?? this.#provider.scopes).join(" "));
    query.set("state", pending.state);
    query.set("code_challenge", sha256(pending.verifier).toBase64(true));
    query.set("code_challenge_method", "S256");
    if (this.#provider.issuer !== undefined) {
      query.set("nonce", pending.nonce);
    }
    if (options.prompt !== undefined) {
      query.set("prompt", options.prompt);
    }
    if (options.loginHint !== undefined) {
      query.set("login_hint", options.loginHint);
    }
    return { url: url.href, sealed: this.#sealer.seal(JSON.stringify(pending)) };
  }

  /** The request that changes the code of `query` for tokens, and the nonce that the ID token must have. */
  exchange(query: URLSearchParams, sealed: string | undefined): FormRequest & { nonce: string } {
    const pending = this.#pendingOf(sealed);
    const state = query.get("state");
    if (pending === null || state === null || !isSame(state, pending.state)) {
      throw new OAuthError("the sign-in did not start in this browser", "ERR_OAUTH_STATE");
    }
    const issuer = query.get("iss");
    const { saysIssuer, answersAs = this.#provider.issuer } = this.#provider;
    if (issuer === null ? saysIssuer : issuer !== answersAs) {
      throw new OAuthError("the answer is of another provider", "ERR_OAUTH_STATE");
    }
    const reason = query.get("error");
    const code = query.get("code");
    if (reason !== null || code === null) {
      const message = "the provider did not give access";
      throw new OAuthError(message, "ERR_OAUTH_DENIED", reason ?? undefined);
    }
    const request = this.#tokenRequest([
      ["grant_type", "authorization_code"],
      ["code", code],
      ["redirect_uri", this.#client.redirectUri],
      ["code_verifier", pending.verifier],
    ]);
    return { ...request, nonce: pending.nonce };
  }

  /** The request of new tokens. */
  refresh(refreshToken: string): FormRequest {
    return this.#tokenRequest([["grant_type", "refresh_token"], ["refresh_token", refreshToken]]);
  }

  #tokenRequest(fields: [string, string][]): FormRequest {
    const { clientId, clientSecret } = this.#client;
    const headers: [string, string][] = [["accept", "application/json"], ["content-type", FORM]];
    const body = new URLSearchParams(fields);
    if (this.#provider.isBasic) {
      const pair = Bytes.from(`${formText(clientId)}:${formText(clientSecret)}`);
      headers.push(["authorization", `Basic ${pair.toBase64()}`]);
    } else {
      body.set("client_id", clientId);
      body.set("client_secret", clientSecret);
    }
    return { url: this.#provider.token, headers, body: body.toString() };
  }

  #pendingOf(sealed: string | undefined): Pending | null {
    const opened = sealed === undefined ? null : this.#sealer.open(sealed);
    const value: unknown = opened === null ? null : JSON.parse(opened.text);
    if (!is<Pending>(value) || value.until <= Date.now()) {
      return null;
    }
    return value.issuer === (this.#provider.issuer ?? "") ? value : null;
  }

  /** The claims of an ID token (OpenID Connect Core 1.0, section 3.1.3.7). `nonce` is that of the sign-in. */
  async idToken(token: string, keys: JwksSource, nonce: string): Promise<IdTokenClaims> {
    const { issuer } = this.#provider;
    if (issuer === undefined) {
      throw new OAuthError("the provider gives no ID tokens", "ERR_OAUTH_ID_TOKEN");
    }
    const { payload } = decode(token);
    const tenant = is<{ tid: string }>(payload) ? payload.tid : undefined;
    const claims = await verify<IdTokenClaims>(token, keys, {
      issuer: issuerFor(issuer, tenant),
      audience: this.#client.clientId,
      clockTolerance: Duration.minutes(1),
      algorithms: ["RS256", "PS256", "ES256", "ES384", "EdDSA"],
    });
    const isOfClient = claims.azp === undefined
      ? !Array.isArray(claims.aud) || claims.aud.length === 1
      : claims.azp === this.#client.clientId;
    const isOfSignIn = claims.nonce !== undefined && isSame(claims.nonce, nonce);
    // Without a `sub` nobody signed in, and a program would take all of them for the same person.
    if (!isOfClient || !isOfSignIn || claims.sub === "") {
      throw new OAuthError("the ID token is not of this sign-in", "ERR_OAUTH_ID_TOKEN");
    }
    return claims;
  }
}

interface TokenAnswer {
  access_token: string;
  token_type: string;
  refresh_token?: string;
  expires_in?: number;
  id_token?: string;
  scope?: string;
}

/** The tokens of the answer `text`, with the status `status`. */
export function tokensOf(status: number, text: string): OAuthTokens {
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch {
    throw new OAuthError("the answer of the provider is not JSON", "ERR_OAUTH_PROVIDER");
  }
  // GitHub gives its errors with a 200.
  if (is<{ error: string }>(value)) {
    throw new OAuthError("the provider refused the request", "ERR_OAUTH_PROVIDER", value.error);
  }
  if (status !== 200 || !is<TokenAnswer>(value) || value.token_type.toLowerCase() !== "bearer") {
    throw new OAuthError("the answer of the provider has no token", "ERR_OAUTH_PROVIDER");
  }
  const tokens: OAuthTokens = { accessToken: value.access_token };
  if (value.refresh_token !== undefined) {
    tokens.refreshToken = value.refresh_token;
  }
  if (value.expires_in !== undefined) {
    tokens.expiresIn = Duration.seconds(value.expires_in);
  }
  if (value.id_token !== undefined) {
    tokens.idToken = value.id_token;
  }
  if (value.scope !== undefined) {
    tokens.scope = value.scope;
  }
  return tokens;
}
