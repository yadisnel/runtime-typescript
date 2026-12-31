// `parseCookie` and `serializeCookie`: the defaults, what they refuse, and the values that go and come back.
import { type CookieOptions, parseCookie, serializeCookie } from "rt:http";
import { Duration } from "rt:time";

function written(name: string, value: string, options?: CookieOptions): string {
  try {
    return serializeCookie(name, value, options);
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code} ${error.message}` : "another";
  }
}

function read(header: string): string {
  return parseCookie(header).map(([name, value]) => `${name}[${value}]`).join(" ");
}

export function run(): string {
  const values = ["", "plain", "a b", 'q"uo;te,', "100%", "%41", "ñ€𝒳", "back\\slash", "a=b"];
  const back = values.map((value) => {
    const header = written("v", value).split(";")[0] ?? "";
    return `${header} ${parseCookie(header).map((pair) => pair[1]).join("") === value}`;
  });
  return [
    written("id", "1"),
    written("id", "1", { secure: false, httpOnly: false, sameSite: "strict", path: "/a b" }),
    written("id", "1", { sameSite: "none", partitioned: true, domain: "example.com" }),
    written("id", "", { expires: new Date(0) }),
    written("id", "1", { maxAge: Duration.days(30) }),
    written("id", "1", { expires: new Date(0), maxAge: Duration.millis(1999) }),
    written("id", "1", { maxAge: Duration.ZERO }),
    written("__Host-id", "1"),
    written("__Secure-id", "1", { domain: "example.com" }),
    ...back,
    written("", "1"),
    written("a b", "1"),
    written("ñ", "1"),
    written("id", "1", { path: "/; Domain=evil.example" }),
    written("id", "1", { domain: "a\r\nb" }),
    written("id", "1", { expires: new Date(Number.NaN) }),
    written("id", "1", { secure: false, sameSite: "none" }),
    written("id", "1", { secure: false, partitioned: true }),
    written("__Secure-id", "1", { secure: false }),
    written("__host-id", "1", { path: "/a" }),
    written("__Host-id", "1", { domain: "example.com" }),
    read("a=1; b=2;a=3"),
    read(' a = "1" ;; =x; none; c=; d="; e=%zz; f=%C3%B1; g=x=y'),
    read(""),
  ].join("\n");
}
