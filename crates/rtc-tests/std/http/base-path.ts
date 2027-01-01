// Where a redirect of a program under a `base_path` leads.
// @std: web/base_path
// @std: web/under_base
import { leadsTo } from "rt:web/base_path";
import { underBase } from "rt:web/under_base";

const HERE = new URL("https://a.example/shop/item?id=7");

export function run(): string {
  const texts = ["/users?a=1#b", "../other", "?page=2", "", "https://a.example/x", "//b.example/x", "/\\b.example/x"];
  return [
    ...texts.map((text) => `'${text}' ${leadsTo(text, HERE, "/app").href} ${leadsTo(text, HERE, "").href}`),
    leadsTo(new URL("https://a.example/app/x"), HERE, "/app").href,
    ...["/app/_a/x.1.css", "/_a/x", "/app/a", "/app"].map((path) => `${underBase(path, "/app")} ${underBase(path, "")}`),
  ].join("\n");
}
