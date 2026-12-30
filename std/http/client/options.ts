// The options of a client (034 FR-006, FR-009).
import { answeredNow, NONE, nanosOf, whole } from "../../net/calls.ts";
import { wholeOf } from "../../net/native.ts";
import { pemOf, type TlsClientOptions } from "../../net/tls.ts";
import { Duration } from "../../time/duration.ts";
import type { Fields } from "../../web/native.ts";
import { allowedBlocks, deniedBlocks } from "../../web/outbound.ts";
import { clientCall, NEW } from "./calls.ts";
import type { CookieJar } from "./cookie_jar.ts";
import type { RetryOptions } from "./retry.ts";

/** Where a client may connect. */
export interface OutboundPolicy {
  /** Whether it may connect to private addresses and to those of this machine. */
  readonly allowPrivate: boolean;
  /** Blocks of addresses that it may connect to, though they are private. */
  readonly allow: readonly string[];
  /** Blocks of addresses that it never connects to. */
  readonly deny: readonly string[];
  /** Whether it speaks only HTTPS and follows no redirect to another host. */
  readonly strict: boolean;
}

/**
 * The policy for the URLs that come from outside, as those of webhooks.
 * @example
 * ```ts
 * const webhooks = httpClient({ policy: strictPolicy() });
 * ```
 */
export function strictPolicy(): OutboundPolicy {
  return { allowPrivate: false, allow: [], deny: [], strict: true };
}

/** What all the requests of an `HttpClient` share. */
export interface ClientOptions {
  baseUrl?: string;
  headers?: [string, string][] | Fields | Headers;
  timeout?: Duration;
  connectTimeout?: Duration;
  maxConnectionsPerHost?: i32;
  idleTimeout?: Duration;
  http2?: "auto" | false;
  retry?: RetryOptions;
  /** The URL of a proxy; `null` for none, also when the environment has one. */
  proxy?: string | null;
  tls?: TlsClientOptions;
  jar?: CookieJar;
  followRedirects?: i32;
  allowPrivate?: boolean;
  policy?: OutboundPolicy;
}

const CONNECT_TIMEOUT: Duration = Duration.seconds(10);

function stapleOf(ocsp: "stapled" | "required" | "off" | undefined): i64 {
  if (ocsp === "required") {
    return 1;
  }
  return ocsp === "off" ? 2 : 0;
}

/** Makes the client of this core that the options describe, and gives its number. */
export function newClient(options: ClientOptions): i64 {
  const { maxConnectionsPerHost: most, idleTimeout: idle, tls = {}, proxy } = options;
  // A policy says by itself what it allows; without one, the project does. What the project denies is for every client.
  const policy = options.policy ?? { ...strictPolicy(), strict: false, allow: allowedBlocks() };
  const denied = [...policy.deny, ...deniedBlocks()];
  const call = clientCall(NEW)
    .flag(options.http2 !== false)
    .number(most === undefined ? NONE : whole(most))
    .number(nanosOf(idle))
    .number(nanosOf(options.connectTimeout ?? CONNECT_TIMEOUT))
    .flag(proxy === undefined)
    .flag(options.allowPrivate ?? policy.allowPrivate)
    .flag(policy.strict)
    .flag(tls.minVersion === "1.3")
    .flag(tls.insecureSkipVerify === true)
    .number(stapleOf(tls.ocsp))
    .number(wholeOf(policy.allow.length))
    .number(wholeOf(denied.length))
    .text(proxy ?? "")
    .text(pemOf(tls.ca))
    .text(pemOf(tls.cert))
    .text(pemOf(tls.key))
    .text(pemOf(tls.crl));
  for (const block of [...policy.allow, ...denied]) {
    call.text(block);
  }
  answeredNow(call);
  const id = call.numberAt(0);
  call.end();
  return id;
}
