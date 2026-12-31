// The locale of a request in a project whose paths start with it.
// @setting: i18n.routing=prefix
// @std: web/context
import { Ctx } from "rt:http";
import { locale } from "rt:i18n";

function of(path: string): string {
  const headers: [string, string][] = [["cookie", "locale=fr"], ["accept-language", "de"]];
  const ctx = Ctx.of(new Request(`https://a.example${path}`, { headers }), {});
  return `${path} ${locale(ctx)}`;
}

export function run(): string {
  // A first segment that is no locale leaves it to the cookie.
  const paths = ["/es", "/es/cart", "/ES/cart", "/es-MX/cart", "/", "/cart/es", "/zz/cart", "/es-offers/cart", "/%/cart", "//es"];
  return paths.map(of).join("\n");
}
