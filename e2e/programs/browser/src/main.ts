// An application with a form, for the tests of `rt:test/browser`.

import { readText } from "rt:fs";
import { type Ctx, HttpError } from "rt:http";

const STYLE =
  "body { font: 16px sans-serif; background: #fff; color: #111 }" +
  "@media (prefers-color-scheme: dark) { body { background: #111; color: #fff } }";

function page(title: string, body: string, status: number = 200): Response {
  const html =
    `<!DOCTYPE html><html lang="en"><meta charset="utf-8"><title>${title}</title>` +
    `<style>${STYLE}</style><main>${body}</main></html>`;
  return new Response(html, { status, headers: { "content-type": "text/html; charset=utf-8" } });
}

const FORM = `<h1>Sign up</h1>
<form method="post" action="/sign-up">
<p><label>Name <input name="name" required></label></p>
<p><label>Email <input name="email" type="email"></label></p>
<p><button data-testid="send">Create account</button></p>
</form>
<p id="seen">no script</p>
<script>
  const dark = matchMedia("(prefers-color-scheme: dark)").matches;
  document.getElementById("seen").textContent = [navigator.language, dark ? "dark" : "light", innerWidth].join(" ");
  console.log("ready", 1);
</script>`;

/** A button that comes late, moves nothing and counts its clicks. */
const LATE = `<h1>Late</h1><p role="status">0</p>
<script>
  setTimeout(() => {
    const button = document.createElement("button");
    button.disabled = true;
    button.textContent = "Count";
    button.onclick = (event) => {
      const status = document.querySelector("[role=status]");
      status.textContent = String(Number(status.textContent) + (event.isTrusted ? 1 : 100));
    };
    document.querySelector("main").append(button);
    setTimeout(() => { button.disabled = false; }, 200);
  }, 200);
</script>`;

/** The page of a rule of accessibility: what breaks it or the same once it is mended. */
async function ruled(rule: string, kind: string): Promise<Response> {
  const text = await readText("tests/a11y.txt");
  const part = text.split("\n=== ").find((one) => one.startsWith(`${rule}\n`)) ?? "";
  const [, wrong = "", right = ""] = part.split(/\n--- (?:wrong|right)\n/);
  const given = (kind === "wrong" ? wrong : right).trim();
  const inMain = /<(?:body|main)/.test(given) ? given : `<main>${given}</main>`;
  const title = given.startsWith("<title") ? "" : "<title>Test</title>";
  const html = given.startsWith("<html") ? given : `<html lang="en">${title}${inMain}</html>`;
  return new Response(
    `<!DOCTYPE html>${html}`,
    { headers: { "content-type": "text/html; charset=utf-8" } },
  );
}

export default {
  async fetch(req: Request, ctx: Ctx): Promise<Response> {
    const url = new URL(req.url);
    switch (`${req.method} ${url.pathname}`) {
      case "GET /":
        return page("Sign up", FORM);
      case "POST /sign-up": {
        const name = new URLSearchParams(await req.text()).get("name") ?? "";
        const headers = {
          location: "/welcome",
          "set-cookie": `name=${encodeURIComponent(name)}; Path=/`,
        };
        return new Response(null, { status: 303, headers });
      }
      case "GET /welcome": {
        const name = /name=([^;]*)/.exec(ctx.headers.get("cookie") ?? "")?.[1] ?? "nobody";
        return page("Welcome", `<h1>Welcome, ${decodeURIComponent(name)}</h1>`);
      }
      case "GET /late":
        return page("Late", LATE);
      case "GET /rule":
        return await ruled(url.searchParams.get("rule") ?? "", url.searchParams.get("kind") ?? "");
      default:
        throw new HttpError(404, "no page is there");
    }
  },
};
