// `Cookies`: what a request brought, what the answer sets, and what is read after a change.
import { Cookies } from "rt:http";

function shown(cookies: Cookies): string {
  return cookies.getAll().map(([name, value]) => `${name}=${value}`).join("|");
}

export function run(): string {
  const answer = new Headers({ "set-cookie": "other=1" });
  const cookies = Cookies.of(new Headers({ cookie: 'id=1; id=2; theme="a%20b"' }), answer);
  const out = [
    shown(cookies),
    `${cookies.get("id")} ${cookies.get("theme")} ${cookies.get("none")}`,
  ];
  const pairs = cookies.getAll();
  pairs.pop();
  out.push(`${cookies.getAll().length}`);

  cookies.set("id", "3 4");
  cookies.set("id", "5", { path: "/shop" });
  cookies.set("id", "6", { secure: false });
  out.push(shown(cookies), ...answer.getSetCookie());

  cookies.delete("id", { path: "/shop" });
  cookies.delete("theme", { domain: "example.com" });
  cookies.delete("__Host-a");
  cookies.delete("b", { sameSite: "none" });
  cookies.set("c", "7");
  cookies.delete("c", { partitioned: true });
  out.push(`${shown(cookies)}.`, `${cookies.get("id")}`, ...answer.getSetCookie());

  try {
    cookies.set("a b", "1");
  } catch (error) {
    out.push(error instanceof TypeError ? `${error.code}` : "another");
  }
  out.push(`${answer.getSetCookie().length}`, shown(Cookies.of(new Headers(), new Headers())));
  return out.join("\n");
}
