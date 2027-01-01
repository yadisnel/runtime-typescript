// `CookieJar`, with the rules of RFC 6265, section 5.
import { type Cookie, CookieJar } from "rt:http";

const lines: string[] = [];

function shown(cookies: Cookie[]): string {
  return cookies.map((one) => `${one.name}=${one.value}`).join("; ");
}

function show(name: string, text: string): void {
  lines.push(`${name}: ${text}`);
}

function kept(url: string, line: string): string {
  const jar = new CookieJar();
  jar.set(url, line);
  const [one] = jar.toJSON().cookies;
  return one === undefined ? "nothing" : JSON.stringify(one);
}

function rules(): void {
  const url = "https://www.example.com/shop/cart/list?x=1";
  const texts = [
    "a=1",
    " a = b=c ; Path=/shop; HttpOnly; Secure",
    "a=1; Domain=.EXAMPLE.com",
    "a=1; domain=www.example.com",
    "a=1; Domain=other.com",
    "a=1; Domain=com",
    "a=1; Domain=ample.com",
    "a=1; Domain=",
    "a=1; Path=x",
    "a",
    "=1",
    "",
    'a="q"',
    "a=1; Max-Age=0",
    "a=1; Max-Age=-5",
    "a=1; Max-Age=x",
    "a=1; Expires=Thu, 01 Jan 1970 00:00:00 GMT",
    "a=1; Expires=Wed, 09 Jun 2100 10:18:14 GMT",
    "a=1; Expires=Wed, 09 Jun 2100 10:18:14 GMT; Expires=x",
    "a=1\u0001",
    "__Host-a=1; Secure; Path=/",
    "__Host-a=1; Secure",
    "__Secure-a=1",
  ];
  for (const text of texts) {
    show(JSON.stringify(text), kept(url, text));
  }
  show("secure over HTTP", kept("http://example.com/", "a=1; Secure"));
  show("secure in this machine", kept("http://127.0.0.1/", "a=1; Secure"));
  show("an address", kept("http://10.0.0.1/", "a=1; Domain=0.0.1"));
  show("its own address", kept("http://10.0.0.1/", "a=1; Domain=10.0.0.1"));
}

function dates(): void {
  const texts = [
    "Wed, 09 Jun 2100 10:18:14 GMT",
    "Wednesday, 09-Jun-2100 10:18:14 GMT",
    "Wed Jun  9 10:18:14 2100",
    "9 june 2100 1:2:3",
    "09 Jun 69 10:18:14",
    "31 Jun 2100 10:18:14",
    "09 Jun 2100 24:00:00",
    "09 Jun 2100",
    "10:18:14 09 xyz 2100",
    "09 Jun 1600 10:18:14",
    "09 Jun 21000 10:18:14",
    "10:18:14x 9th Jun 2100",
  ];
  for (const text of texts) {
    const jar = new CookieJar();
    jar.set("http://a.b/", `a=1; Expires=${text}`);
    const [one] = jar.toJSON().cookies;
    const at = one?.expires;
    show(
      text,
      one === undefined ? "over" : at === undefined ? "no date" : new Date(at).toISOString(),
    );
  }
}

function sent(): void {
  const jar = new CookieJar();
  jar.set("https://example.com/", "root=1");
  jar.set("https://example.com/", "all=2; Domain=example.com");
  jar.set("https://example.com/a/b", "deep=3");
  jar.set("https://example.com/", "secret=4; Secure");
  jar.set("https://example.com/", "root=5");
  for (const url of [
    "https://example.com/",
    "https://example.com/a",
    "https://example.com/a/c",
    "https://example.com/ab",
    "http://example.com/a/",
    "https://www.example.com/a/",
    "https://badexample.com/",
  ]) {
    show(url, shown(jar.get(url)));
  }
  const copy = CookieJar.fromJSON(jar.toJSON());
  jar.clear();
  show("cleared", shown(jar.get("https://example.com/")));
  show("restored", shown(copy.get(new URL("https://example.com/"))));
  copy.set("https://example.com/", "root=; Max-Age=0");
  show("deleted", shown(copy.get("https://example.com/")));
}

/** What came over HTTP neither takes the place of a secure cookie nor hides it. */
function secured(): void {
  const lines = [
    "id=2",
    "id=2; Path=/a",
    "id=2; Domain=example.com",
    "id=2; Path=/",
    "ID=2",
    "id=; Max-Age=0",
  ];
  for (const line of lines) {
    const jar = new CookieJar();
    jar.set("https://www.example.com/", "id=1; Secure");
    jar.set("http://www.example.com/", line);
    show(`over HTTP ${line}`, shown(jar.get("https://www.example.com/a/b")));
  }
  const jar = new CookieJar();
  jar.set("https://www.example.com/a/", "id=1; Secure");
  jar.set("http://www.example.com/", "id=2");
  show("of a shorter path", shown(jar.get("https://www.example.com/a/b")));
  jar.set("http://example.com/a/", "id=3; Domain=example.com");
  show("of the domain above", shown(jar.get("https://www.example.com/a/b")));
  jar.set("https://www.example.com/a/", "id=4");
  show("over HTTPS", shown(jar.get("https://www.example.com/a/b")));
}

function limits(): void {
  const jar = new CookieJar();
  for (let at: i32 = 0; at < 52; at += 1) {
    jar.set("https://example.com/", `c${at}=1`);
  }
  const names = jar.get("https://example.com/").map((one) => one.name);
  show("of a host", `${names.length} ${names[0]}`);
  jar.set("https://other.com/", `big=${"x".repeat(5000)}`);
  jar.set("https://full.com/", "kept=1; Secure");
  for (let at: i32 = 0; at < 60; at += 1) {
    jar.set("http://full.com/", `c${at}=1`);
  }
  const ofFull = jar.get("https://full.com/").map((one) => one.name);
  show("the secure one stays", `${ofFull.length} ${ofFull[0]} ${ofFull[1]}`);
  show("too long", shown(jar.get("https://other.com/")));
}

export function run(): string {
  rules();
  dates();
  sent();
  secured();
  limits();
  return lines.join("\n");
}
