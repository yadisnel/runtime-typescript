// The options of `redis.connect` (037 FR-002).
import type { Call } from "../lang/calls.ts";
import { whole } from "../net/calls.ts";
import { wholeOf } from "../net/native.ts";
import { numberOfStaples, pemOf, type TlsClientOptions } from "../net/tls.ts";
import { URL } from "../web/url.ts";
import { RedisError } from "./errors.ts";

export interface ConnectOptions {
  tls?: TlsClientOptions;
  poolSize?: i32;
  database?: i32;
  username?: string;
  password?: string;
  sentinel?: { master: string; nodes: string[] };
  cluster?: boolean;
}

/** What the servers are, as `calls.rs` numbers them. */
const SERVER: i64 = 0;
const SOCKET: i64 = 1;
const CLUSTER: i64 = 2;
const SENTINEL: i64 = 3;

const PORT: i64 = 6379;
const SENTINEL_PORT: i64 = 26379;
const POOL: i32 = 2;
const MOST_PORTS: i64 = 65535;

function wrong(message: string): RedisError {
  return new RedisError(message, "ERR_REDIS_CONFIG", "");
}

/** The number in a text that has only digits. */
function numberIn(text: string, name: string): i64 {
  if (!/^\d{1,9}$/.test(text)) {
    throw wrong(`${name} is not a number: ${text}`);
  }
  return wholeOf(Number(text));
}

function portIn(text: string, usual: i64): i64 {
  const port = text === "" ? usual : numberIn(text, "the port");
  if (port > MOST_PORTS) {
    throw wrong(`the port is not between 0 and 65535: ${text}`);
  }
  return port;
}

/** Adds the host and the port of `host:port`, where an address of IPv6 is in brackets. */
function putNode(call: Call, node: string): void {
  const colon = node.lastIndexOf(":");
  const hasPort = colon > node.lastIndexOf("]");
  const host = hasPort ? node.slice(0, colon) : node;
  const port = hasPort ? node.slice(colon + 1) : "";
  call.text(host.replace(/^\[|\]$/g, "")).number(portIn(port, SENTINEL_PORT));
}

function putServers(call: Call, url: URL, options: ConnectOptions): void {
  const { sentinel } = options;
  if (sentinel !== undefined) {
    call.number(SENTINEL).text(sentinel.master).number(wholeOf(sentinel.nodes.length));
    for (const node of sentinel.nodes) {
      putNode(call, node);
    }
    return;
  }
  if (url.protocol === "unix:") {
    call.number(SOCKET).text(decodeURIComponent(url.pathname)).number(0);
    return;
  }
  const host = url.hostname.replace(/^\[|\]$/g, "");
  call
    .number(options.cluster === true ? CLUSTER : SERVER)
    .text("")
    .number(1)
    .text(host === "" ? "127.0.0.1" : host)
    .number(portIn(url.port, PORT));
}

function putOptional(call: Call, text: string | undefined): void {
  if (text === undefined || text === "") {
    call.flag(false);
  } else {
    call.flag(true).text(text);
  }
}

function putTls(call: Call, options: TlsClientOptions | undefined): void {
  if (options === undefined) {
    call.flag(false);
    return;
  }
  call
    .flag(true)
    .text(pemOf(options.ca))
    .text(pemOf(options.cert))
    .text(pemOf(options.key))
    .text(pemOf(options.crl))
    .flag(options.minVersion === "1.3")
    .flag(options.insecureSkipVerify ?? false)
    .number(numberOfStaples(options.ocsp ?? "stapled"));
}

/** The number of the database in the path of a URL. */
function databaseIn(url: URL): i64 {
  const path = url.pathname.slice(1);
  return url.protocol === "unix:" || path === "" ? 0 : numberIn(path, "the database");
}

/** Adds what the crate needs to connect. The options win over the URL. */
export function putOptions(call: Call, address: string, options: ConnectOptions): Call {
  const url = new URL(address);
  if (url.protocol !== "redis:" && url.protocol !== "rediss:" && url.protocol !== "unix:") {
    throw wrong(`${url.protocol} is not \`redis:\`, \`rediss:\` nor \`unix:\``);
  }
  const { database, poolSize = POOL } = options;
  if (poolSize < 1 || (database !== undefined && database < 0)) {
    throw wrong("`poolSize` starts at 1, and `database` at 0");
  }
  putServers(call, url, options);
  putOptional(call, options.username ?? decodeURIComponent(url.username));
  putOptional(call, options.password ?? decodeURIComponent(url.password));
  call.number(database === undefined ? databaseIn(url) : whole(database)).number(whole(poolSize));
  putTls(call, url.protocol === "rediss:" ? (options.tls ?? {}) : options.tls);
  return call;
}
