// The providers of `oauth`, as each one publishes them in its discovery document or its documentation.

import { is } from "../validate/mod.ts";

/** What the program needs of a provider. */
export interface Provider {
  /** The `iss` of its ID tokens; without one it gives no ID tokens. */
  readonly issuer?: string;
  readonly authorization: string;
  readonly token: string;
  readonly jwks?: string;
  /** Where the profile is, for a provider without ID tokens. */
  readonly profile?: string;
  /** The scopes when the program asks for none. */
  readonly scopes: readonly string[];
  /** Whether the secret of the client goes in `Authorization` and not in the body. */
  readonly isBasic: boolean;
  /** Whether its answer to the browser always says who gives it (RFC 9207). */
  readonly saysIssuer: boolean;
  /** What that answer says, for a provider that has no `issuer`. */
  readonly answersAs?: string;
}

export type ProviderName = "google" | "github" | "microsoft" | "apple";

/** An issuer whose endpoints are in `/.well-known/openid-configuration`. */
export interface OidcDiscovery {
  readonly issuer: string;
}

/** The place of the tenant in the issuer of Microsoft, which is another one for each organization. */
export const TENANT = "{tenantid}";

const PROVIDERS: Readonly<Record<ProviderName, Provider>> = {
  google: {
    issuer: "https://accounts.google.com",
    authorization: "https://accounts.google.com/o/oauth2/v2/auth",
    token: "https://oauth2.googleapis.com/token",
    jwks: "https://www.googleapis.com/oauth2/v3/certs",
    scopes: ["openid", "email", "profile"],
    isBasic: false,
    saysIssuer: true,
  },
  github: {
    authorization: "https://github.com/login/oauth/authorize",
    token: "https://github.com/login/oauth/access_token",
    profile: "https://api.github.com/user",
    scopes: ["read:user", "user:email"],
    isBasic: false,
    saysIssuer: true,
    answersAs: "https://github.com/login/oauth",
  },
  microsoft: {
    issuer: `https://login.microsoftonline.com/${TENANT}/v2.0`,
    authorization: "https://login.microsoftonline.com/common/oauth2/v2.0/authorize",
    token: "https://login.microsoftonline.com/common/oauth2/v2.0/token",
    jwks: "https://login.microsoftonline.com/common/discovery/v2.0/keys",
    scopes: ["openid", "email", "profile"],
    isBasic: false,
    saysIssuer: false,
  },
  apple: {
    issuer: "https://appleid.apple.com",
    authorization: "https://appleid.apple.com/auth/authorize",
    token: "https://appleid.apple.com/auth/token",
    jwks: "https://appleid.apple.com/auth/keys",
    // The others make Apple answer with a form instead of a redirect.
    scopes: ["openid"],
    isBasic: false,
    saysIssuer: false,
  },
};

export function providerNamed(name: ProviderName): Provider {
  return PROVIDERS[name];
}

/** The address of the discovery document of an issuer. */
export function discoveryUrl(issuer: string): string {
  return `${issuer.replace(/\/$/, "")}/.well-known/openid-configuration`;
}

interface Metadata {
  issuer: string;
  authorization_endpoint: string;
  token_endpoint: string;
  jwks_uri: string;
  token_endpoint_auth_methods_supported?: string[];
  authorization_response_iss_parameter_supported?: boolean;
}

/** Whether `text` is an address over TLS, or one of HTTP in this machine. */
export function isSafe(text: string): boolean {
  const url = URL.parse(text);
  if (url === null) {
    return false;
  }
  const isLocal = ["localhost", "127.0.0.1", "[::1]"].includes(url.hostname);
  return url.protocol === "https:" || (url.protocol === "http:" && isLocal);
}

/** The provider of the discovery document `text` of `issuer`; null when it is not of that issuer or is no such document. */
export function providerOf(issuer: string, text: string): Provider | null {
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch {
    return null;
  }
  if (!is<Metadata>(value) || value.issuer !== issuer) {
    return null;
  }
  const { authorization_endpoint: authorization, token_endpoint: token, jwks_uri: jwks } = value;
  if (![authorization, token, jwks].every(isSafe)) {
    return null;
  }
  const methods = value.token_endpoint_auth_methods_supported ?? ["client_secret_basic"];
  return {
    issuer,
    authorization,
    token,
    jwks,
    scopes: ["openid", "email", "profile"],
    isBasic: !methods.includes("client_secret_post"),
    saysIssuer: value.authorization_response_iss_parameter_supported ?? false,
  };
}
