// `ip` of `rt:net`: the texts of addresses, without a lookup. An address is a list of groups of 16 bits: two
// for IPv4 and eight for IPv6.

const COLON = ":";
const DOT = ".";
const GAP = "::";
const ZONE = "%";
const GROUP_BITS = 16;
const IPV4_GROUPS = 2;
const IPV6_GROUPS = 8;
/** The groups of an IPv6 address before the IPv4 one that it may have. */
const MAPPED_GROUPS = IPV6_GROUPS - IPV4_GROUPS;
const MAPPED = 0xffff;
const MAX_BYTE = 255;
const NOT_A_NUMBER = -1;

/** RFC 1918, RFC 4193, loopback and link-local. */
const PRIVATE_BLOCKS = [
  "10.0.0.0/8",
  "172.16.0.0/12",
  "192.168.0.0/16",
  "127.0.0.0/8",
  "169.254.0.0/16",
  "::1/128",
  "fc00::/7",
  "fe80::/10",
];

/** An IP address with its family. */
export interface IpAddr {
  readonly address: string;
  readonly family: 4 | 6;
}

function invalid(what: string, text: string): TypeError {
  const error = new TypeError(`Invalid ${what}: ${text}`);
  error.code = "ERR_INVALID_IP_ADDRESS";
  return error;
}

/** A number of `digits` digits at most in a base, or -1. A decimal one has no zero before it. */
function whole(text: string, digits: number, base: 10 | 16): number {
  if (text === "" || text.length > digits || (base === 10 && text.length > 1 && text[0] === "0")) {
    return NOT_A_NUMBER;
  }
  let value = 0;
  for (const char of text.toLowerCase()) {
    const digit = "0123456789abcdef".indexOf(char);
    if (digit < 0 || digit >= base) {
      return NOT_A_NUMBER;
    }
    value = value * base + digit;
  }
  return value;
}

function groupsOf4(text: string): number[] | null {
  const bytes = text.split(DOT).map((part) => whole(part, 3, 10));
  const [a, b, c, d] = bytes;
  if (
    bytes.length !== 4 || a === undefined || b === undefined || c === undefined || d === undefined
  ) {
    return null;
  }
  const areBytes = bytes.every((byte) => byte >= 0 && byte <= MAX_BYTE);
  return areBytes ? [a * 256 + b, c * 256 + d] : null;
}

/** The groups on one side of `::`. Only the end of an address may be an IPv4 one. */
function groupsOfSide(text: string, isEnd: boolean): number[] | null {
  if (text === "") {
    return [];
  }
  const groups: number[] = [];
  const parts = text.split(COLON);
  for (const [at, part] of parts.entries()) {
    const four = isEnd && at === parts.length - 1 && part.includes(DOT) ? groupsOf4(part) : null;
    const group = whole(part, 4, 16);
    if (four !== null) {
      groups.push(...four);
    } else if (group >= 0) {
      groups.push(group);
    } else {
      return null;
    }
  }
  return groups;
}

function groupsOf6(text: string): number[] | null {
  const sides = text.split(GAP);
  const start = groupsOfSide(sides[0] ?? "", sides.length === 1);
  const end = groupsOfSide(sides[1] ?? "", true);
  if (start === null || end === null || sides.length > 2) {
    return null;
  }
  const missing = IPV6_GROUPS - start.length - end.length;
  if (sides.length === 1 ? missing !== 0 : missing < 1) {
    return null;
  }
  return [...start, ...new Array<number>(missing).fill(0), ...end];
}

/** The part of an address before its zone, and the zone with its `%`. */
function zoned(text: string): [string, string] {
  const at = text.indexOf(ZONE);
  return at < 0 ? [text, ""] : [text.slice(0, at), text.slice(at)];
}

/** The groups of an address, or `null` for another text. Only IPv6 has zones. */
function groupsOf(text: string): number[] | null {
  const [address, zone] = zoned(text);
  if (!address.includes(COLON)) {
    return zone === "" ? groupsOf4(address) : null;
  }
  return zone === "" || /^%[\w.:-]+$/.test(zone) ? groupsOf6(address) : null;
}

function needed(text: string): number[] {
  const groups = groupsOf(text);
  if (groups === null) {
    throw invalid("address", text);
  }
  return groups;
}

function isMapped(groups: readonly number[]): boolean {
  return groups.length === IPV6_GROUPS &&
    groups[MAPPED_GROUPS - 1] === MAPPED &&
    groups.slice(0, MAPPED_GROUPS - 1).every((group) => group === 0);
}

/** An IPv4 address as the one of IPv6 that has it, in `::ffff:0:0/96`. */
function mapped(groups: readonly number[]): readonly number[] {
  return groups.length === IPV4_GROUPS ? [0, 0, 0, 0, 0, MAPPED, ...groups] : groups;
}

function textOf4(groups: readonly number[]): string {
  return groups.flatMap((group) => [group >> 8, group & MAX_BYTE]).join(DOT);
}

/** The text of RFC 5952: the first of the longest runs of two zeros or more is `::`. */
function textOf6(groups: readonly number[]): string {
  if (isMapped(groups)) {
    return `::ffff:${textOf4(groups.slice(MAPPED_GROUPS))}`;
  }
  let start = 0;
  let length = 1;
  let run = 0;
  for (const [at, group] of groups.entries()) {
    run = group === 0 ? run + 1 : 0;
    if (run > length) {
      start = at + 1 - run;
      length = run;
    }
  }
  const texts = groups.map((group) => group.toString(16));
  if (length === 1) {
    return texts.join(COLON);
  }
  return `${texts.slice(0, start).join(COLON)}${GAP}${texts.slice(start + length).join(COLON)}`;
}

/**
 * 4 or 6 when a text is an address of that version, and 0 when it is none.
 * @example
 * ```ts
 * console.log(ip.isIP("192.168.1.10")); // 4
 * console.log(ip.isIP("example.com")); // 0
 * ```
 */
export function isIP(s: string): 0 | 4 | 6 {
  const groups = groupsOf(s);
  if (groups === null) {
    return 0;
  }
  return groups.length === IPV4_GROUPS ? 4 : 6;
}

/**
 * The address of a text. Throws when it is none.
 * @example
 * ```ts
 * console.log(ip.parse("::1").family); // 6
 * ```
 */
export function parse(s: string): IpAddr {
  const groups = needed(s);
  if (groups.length === IPV4_GROUPS) {
    return { address: textOf4(groups), family: 4 };
  }
  return { address: textOf6(groups) + zoned(s)[1], family: 6 };
}

/**
 * Whether an address is in a network such as `10.0.0.0/8`.
 * @example
 * ```ts
 * console.log(ip.inCidr("10.1.2.3", "10.0.0.0/8")); // true
 * ```
 */
export function inCidr(addr: string, cidr: string): boolean {
  const address = mapped(needed(addr));
  const slash = cidr.indexOf("/");
  const groups = slash < 0 ? null : groupsOf(cidr.slice(0, slash));
  const bits = whole(cidr.slice(slash + 1), 3, 10);
  if (groups === null || bits < 0 || bits > groups.length * GROUP_BITS) {
    throw invalid("block of addresses", cidr);
  }
  const block = mapped(groups);
  const end = (IPV6_GROUPS - groups.length) * GROUP_BITS + bits;
  return address.every((group, at) => {
    const free = Math.min(Math.max(GROUP_BITS * (at + 1) - end, 0), GROUP_BITS);
    return group >> free === (block[at] ?? 0) >> free;
  });
}

/**
 * Whether an address is of a private network (RFC 1918, RFC 4193), of this machine or of its link. Others, such as
 * `0.0.0.0`, are not of the Internet either: `fetch` has a policy for the addresses that come from outside.
 * @example
 * ```ts
 * console.log(ip.isPrivate("192.168.1.10")); // true
 * ```
 */
export function isPrivate(addr: string): boolean {
  return PRIVATE_BLOCKS.some((block) => inCidr(addr, block));
}
