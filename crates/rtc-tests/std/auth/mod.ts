// The exports of `rt:auth` as its contracts declare them, for the programs of the suites until `std/auth` exists.

import type { Bytes } from "rt:bytes";
import type { Ctx, Middleware, RedisBackend } from "rt:http";
import type { Mailer } from "rt:mail";
import type { Database } from "rt:sql";
import type { Duration } from "rt:time";
import type { Component } from "rt:ui";
import type { Email } from "rt:validate";

export declare function session<S extends Serializable>(options?: { secret?: string | Bytes | (string | Bytes)[]; cookie?: string; ttl?: Duration; rolling?: boolean; store?: "cookie" | RedisBackend | Database }): SessionManager<S>;

export declare function auth<U>(options: { session: SessionManager<{ userId: string }>; load: (id: string) => Promise<U | null> }): Middleware<object, { user: U | null }> & { require(ctx: Ctx): U };

export declare function policy<U, R, A extends string>(rules: Record<A, (user: U, resource: R) => boolean | Promise<boolean>>): Policy<U, R, A>;

export declare function can<U, R, A extends string>(p: Policy<U, R, A>, user: U | null, action: A, resource: R): Promise<boolean>;

export declare function authorize<U, R, A extends string>(p: Policy<U, R, A>, user: U | null, action: A, resource: R): Promise<void>;

export declare class SessionManager<S> {
  read(ctx: Ctx): Promise<S | null>;
  write(ctx: Ctx, data: S): Promise<void>;
  destroy(ctx: Ctx): Promise<void>;
  regenerate(ctx: Ctx): Promise<void>;
  middleware(): Middleware<object, { session: S | null }>;
}

export declare class OAuthClient {
  authorize(ctx: Ctx, options?: { prompt?: string; loginHint?: string }): Promise<Response>;
  callback(ctx: Ctx): Promise<{ tokens: OAuthTokens; idToken?: IdTokenClaims; profile?: OAuthProfile }>;
  refresh(refreshToken: string): Promise<OAuthTokens>;
}

export declare const password: {
  hash(password: string): Promise<string>;
  verify(password: string, phc: string): Promise<boolean>;
  needsRehash(phc: string): boolean;
};

export declare const signedCookie: {
  sign(value: string, secret: string | Bytes): string;
  unsign(signed: string, secrets: (string | Bytes)[]): string | null;
};

export declare const jwt: {
  sign<C extends object>(claims: C, key: JwtKey, options?: { algorithm?: JwtAlgorithm; expiresIn?: Duration; issuer?: string; audience?: string | string[]; subject?: string; kid?: string }): Promise<string>;
  verify<C>(token: string, keys: JwtKey | JwtKey[] | JwksSource, options?: { issuer?: string; audience?: string; clockTolerance?: Duration; algorithms?: string[] }): Promise<C & JwtClaims>;
  decode(token: string): { header: object; payload: object };
};

export declare const jwks: {
  remote(url: string, options?: { cacheTtl?: Duration }): JwksSource;
};

export declare const oauth: {
  client(options: { provider: "google" | "github" | "microsoft" | "apple" | OidcDiscovery; clientId: string; clientSecret: string; redirectUri: string; scopes?: string[] }): OAuthClient;
};

export declare const totp: {
  generate(secret: Bytes, options?: { digits?: 6 | 8; period?: i32 }): string;
  verify(secret: Bytes, code: string, options?: { window?: i32 }): boolean;
  uri(secret: Bytes, account: string, issuer: string): string;
};

/** The `SessionManager` of any data. */
export interface SessionIdentity { read(ctx: Ctx): Promise<unknown> }

export interface PasskeyServerOptions { origin: string; session: SessionIdentity; rpId?: string; name?: string; store?: RedisBackend | Database }

export declare const passkey: {
  server(options: PasskeyServerOptions): Passkeys;
  client(): { register(options: PublicKeyCredentialCreationOptionsJSON): Promise<RegistrationResponseJSON>; authenticate(options: PublicKeyCredentialRequestOptionsJSON): Promise<AuthenticationResponseJSON> };
};

export declare class Passkeys {
  registrationOptions(ctx: Ctx, user: { id: Bytes; name: string; displayName: string }, options?: { residentKey?: "required" | "preferred"; userVerification?: "required" | "preferred" }): Promise<PublicKeyCredentialCreationOptionsJSON>;
  verifyRegistration(ctx: Ctx, response: RegistrationResponseJSON): Promise<StoredCredential>;
  authenticationOptions(ctx: Ctx, options?: { allowCredentials?: Bytes[]; conditional?: boolean; userVerification?: "required" | "preferred" }): Promise<PublicKeyCredentialRequestOptionsJSON>;
  verifyAuthentication(ctx: Ctx, response: AuthenticationResponseJSON, credential: StoredCredential | undefined): Promise<{ newSignCount: u32; isBackedUp: boolean }>;
}

export declare const magicLink: {
  send(ctx: Ctx, email: Email, options: { mailer: Mailer; from: string; subject: string; template: Component<{ url: string }>; url: string; redirectTo?: string; store?: RedisBackend | Database }): Promise<void>;
  verify(ctx: Ctx, token: string, options?: { store?: RedisBackend | Database }): Promise<{ email: Email; redirectTo?: string } | null>;
};

// What the contracts name and do not declare.

export interface Policy<U, R, A extends string> { readonly rules: Record<A, (user: U, resource: R) => boolean | Promise<boolean>> }
export type JwtKey = string | Bytes | { readonly pem: string; readonly kid?: string };
export type JwtAlgorithm = "HS256" | "HS384" | "HS512" | "RS256" | "PS256" | "ES256" | "ES384" | "EdDSA";
export interface JwksSource { readonly url: string }
export interface JwtClaims { iss?: string; sub?: string; aud?: string | string[]; exp?: number; iat?: number }
export interface OidcDiscovery { readonly issuer: string }
export interface OAuthTokens { accessToken: string; refreshToken?: string; expiresIn?: Duration }
export interface IdTokenClaims extends JwtClaims { email?: string; name?: string }
export interface OAuthProfile { id: string; email?: string; name?: string }
export interface StoredCredential { id: Bytes; publicKey: string; signCount: u32 }
type Serializable = unknown;
