// The program of `fuzz/targets/set_cookie.rs`: gives a line of `Set-Cookie` to a jar and tells what the jar has, a part of
// each cookie in a line. `U+0001` ends a part, because a client keeps no cookie that has it.
import { type Cookie, CookieJar } from "rt:http";

const END = "\u0001";

function shown(cookies: readonly Cookie[]): string {
  return cookies.map((one) => [one.name, one.value, one.domain, one.path].join(END)).join(`${END}${END}`);
}

export function run(url: string, line: string): string {
  const jar = new CookieJar();
  jar.set(url, line);
  const kept = shown(jar.toJSON().cookies);
  const copy = shown(CookieJar.fromJSON(jar.toJSON()).toJSON().cookies);
  jar.set(url, line);
  const twice = shown(jar.toJSON().cookies);
  return kept === copy && kept === twice ? kept : `different: ${kept} ${copy} ${twice}`;
}
