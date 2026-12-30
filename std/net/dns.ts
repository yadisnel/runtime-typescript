// `dns` of `rt:net` (032 FR-005).

import type { Call } from "../lang/calls.ts";
import { answered, LOOKUP, netCall, RESOLVE, REVERSE, textsFrom, whole } from "./calls.ts";
import { numberOf, wrapped } from "./native.ts";

interface AddressRecord {
  address: string;
  ttl: i32;
}

interface MailRecord {
  exchange: string;
  priority: i32;
}

interface ServiceRecord {
  name: string;
  port: i32;
  priority: i32;
  weight: i32;
}

interface LookupOptions {
  family?: 4 | 6 | 0;
  all?: boolean;
}

/** The types of records, in the order of `TYPES` in `crates/rt-std-net/src/asks.rs`. */
const A: i64 = 0;
const AAAA: i64 = 1;
const CNAME: i64 = 2;
const MX: i64 = 3;
const TXT: i64 = 4;
const SRV: i64 = 5;

/** How many numbers a record of `SRV` has. */
const SERVICE_NUMBERS: i64 = 3;

function intAt(call: Call, place: i64): i32 {
  return wrapped<i64, i32>(call.numberAt(place));
}

/** Asks for the records of a type, which the caller reads. The first number is the time that is left. */
async function resolve(host: string, kind: i64): Promise<Call> {
  return await answered(netCall(RESOLVE).text(host).number(kind));
}

async function addresses(host: string, kind: i64): Promise<AddressRecord[]> {
  const call = await resolve(host, kind);
  const ttl = intAt(call, 0);
  const records = call.texts().map((address): AddressRecord => ({ address, ttl }));
  call.end();
  return records;
}

/**
 * The addresses of a host, as the system finds them.
 * @example
 * ```ts
 * async function addresses(host: string): Promise<string[]> {
 *   return await dns.lookup(host);
 * }
 * ```
 */
export async function lookup(host: string, options: LookupOptions = {}): Promise<string[]> {
  const found = await textsFrom(netCall(LOOKUP).text(host).number(whole(options.family ?? 0)));
  return (options.all ?? true) ? found : found.slice(0, 1);
}

/**
 * The IPv4 addresses of a host in the DNS, with how long each one lasts.
 * @example
 * ```ts
 * async function first(host: string): Promise<string | undefined> {
 *   const [record] = await dns.resolve4(host);
 *   return record?.address;
 * }
 * ```
 */
export async function resolve4(host: string): Promise<AddressRecord[]> {
  return await addresses(host, A);
}

/**
 * The IPv6 addresses of a host in the DNS, with how long each one lasts.
 * @example
 * ```ts
 * async function count(host: string): Promise<number> {
 *   return (await dns.resolve6(host)).length;
 * }
 * ```
 */
export async function resolve6(host: string): Promise<AddressRecord[]> {
  return await addresses(host, AAAA);
}

/**
 * The names that a host is an alias of.
 * @example
 * ```ts
 * async function alias(host: string): Promise<string | undefined> {
 *   const [name] = await dns.resolveCname(host);
 *   return name;
 * }
 * ```
 */
export async function resolveCname(host: string): Promise<string[]> {
  return await textsFrom(netCall(RESOLVE).text(host).number(CNAME));
}

/**
 * The servers that receive the mail of a domain.
 * @example
 * ```ts
 * async function hasMail(domain: string): Promise<boolean> {
 *   return (await dns.resolveMx(domain)).length > 0;
 * }
 * ```
 */
export async function resolveMx(host: string): Promise<MailRecord[]> {
  const call = await resolve(host, MX);
  const records: MailRecord[] = [];
  let at: i64 = 1;
  for (const exchange of call.texts()) {
    records.push({ exchange, priority: intAt(call, at) });
    at += 1;
  }
  call.end();
  return records;
}

/**
 * The texts of a domain in the DNS, each one in its parts.
 * @example
 * ```ts
 * async function hasSpf(domain: string): Promise<boolean> {
 *   const records = await dns.resolveTxt(domain);
 *   return records.some((parts) => parts.join("").startsWith("v=spf1"));
 * }
 * ```
 */
export async function resolveTxt(host: string): Promise<string[][]> {
  const call = await resolve(host, TXT);
  const texts = call.texts();
  const records: string[][] = [];
  let start = 0;
  for (let at: i64 = 1; start < texts.length; at += 1) {
    const end = start + numberOf(call.numberAt(at));
    records.push(texts.slice(start, end));
    start = end;
  }
  call.end();
  return records;
}

/**
 * The hosts and ports of a service.
 * @example
 * ```ts
 * async function servers(): Promise<number> {
 *   return (await dns.resolveSrv("_nats._tcp.example.com")).length;
 * }
 * ```
 */
export async function resolveSrv(name: string): Promise<ServiceRecord[]> {
  const call = await resolve(name, SRV);
  const records: ServiceRecord[] = [];
  let at: i64 = 1;
  for (const target of call.texts()) {
    const [port, priority, weight] = [intAt(call, at), intAt(call, at + 1), intAt(call, at + 2)];
    records.push({ name: target, port, priority, weight });
    at += SERVICE_NUMBERS;
  }
  call.end();
  return records;
}

/**
 * The names of an address.
 * @example
 * ```ts
 * async function nameOf(address: string): Promise<string | undefined> {
 *   const [name] = await dns.reverse(address);
 *   return name;
 * }
 * ```
 */
export async function reverse(ip: string): Promise<string[]> {
  return await textsFrom(netCall(REVERSE).text(ip));
}
