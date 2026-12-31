// `rt:auth`: sessions, passwords, signed values, tokens, sign-ins and codes.

export { type Auth, auth, type AuthOptions } from "./auth.ts";
export * as jwks from "./jwks_remote.ts";
export { JwksError } from "./jwks.ts";
export type {
  JwksSource,
  JwtAlgorithm,
  JwtClaims,
  JwtKey,
  SignOptions,
  VerifyOptions,
} from "./jwt.ts";
export * as jwt from "./jwt.ts";
export { JwtError } from "./jwt_errors.ts";
export {
  OAuthClient,
  type OAuthContext,
  type OAuthOptions,
  type OAuthProfile,
  type ProviderAnswer,
  type ProviderRequest,
  type Send,
  type SignedIn,
} from "./oauth.ts";
export { type IdTokenClaims, OAuthError, type OAuthTokens } from "./oauth_flow.ts";
export * as magicLink from "./magic.ts";
export * as oauth from "./oauth_client.ts";
export * as passkey from "./passkey.ts";
export type { PasskeyClient } from "./passkey.ts";
export {
  type AuthenticationResponseJSON,
  PasskeyError,
  type RegistrationResponseJSON,
  type StoredCredential,
} from "./passkey_ceremony.ts";
export type {
  PublicKeyCredentialCreationOptionsJSON,
  PublicKeyCredentialRequestOptionsJSON,
} from "./passkey_options.ts";
export { Passkeys, type PasskeyServerOptions } from "./passkeys.ts";
export * as password from "./password.ts";
export type { RecordServer, RecordStore } from "./records.ts";
export {
  type CookieJar,
  session,
  type SessionContext,
  SessionError,
  type SessionIdentity,
  SessionManager,
  type SessionOptions,
  type SessionStore,
} from "./session.ts";
export type { Secret } from "./signed.ts";
export * as signedCookie from "./signed.ts";
export * as totp from "./totp.ts";
export { authorize, can, Policy, policy } from "./policy.ts";
