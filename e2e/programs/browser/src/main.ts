// An application with a form, for the tests of `rt:test/browser`.

import { readText } from "rt:fs";
import { type Ctx, HttpError } from "rt:http";
import { Duration } from "rt:time";
import { sleep } from "rt:timer";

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
      const said = document.querySelector("[role=status]");
      said.textContent = String(Number(said.textContent) + (event.isTrusted ? 1 : 100));
    };
    document.querySelector("main").append(button);
    setTimeout(() => { button.disabled = false; }, 200);
  }, 200);
</script>`;

/** Controls with each kind of label, and texts that a locator has to tell apart. */
const PARTS = `<h1>Parts</h1>
<p><label for="first">First name</label> <input id="first" value="Ana"></p>
<p><input id="nick" aria-label="Nickname"></p>
<p><span id="town-name">Home town</span> <input id="town" aria-labelledby="town-name"></p>
<p><textarea id="late" aria-label="Notes" readonly></textarea>
<button id="write">Write</button></p>
<section><p id="greeting">Good   <b>day</b></p></section>
<p><button aria-hidden="true" tabindex="-1">Secret</button></p>
<style>
#keep::before { content: url("data:image/gif;base64,R0lGODlhAQABAAAAACw="); }
#more::after { content: " (a / b)"; }
#star::before { content: "*" / "Starred"; }
</style>
<p><button id="keep">Keep</button> <button id="more">More</button> <button id="star"></button></p>
<p data-testid="ghost" style="visibility: hidden">Ghost</p>
<p role="status"></p>
<script>
  const notes = document.getElementById("late");
  const said = document.querySelector("[role=status]");
  for (const type of ["input", "change"]) {
    notes.addEventListener(type, () => { said.textContent += type + " "; });
  }
  document.getElementById("write").onclick = () => {
    setTimeout(() => { notes.readOnly = false; }, 300);
  };
</script>`;

/** A button that something covers for a while and one that moves for a while, once somebody asks for it. */
const BUSY = `<h1>Busy</h1><p role="status"></p>
<p><button id="cover">Cover</button> <button id="under">Under</button></p>
<p><button id="move">Move</button> <button id="runner">Runner</button></p>
<div id="over" hidden style="position: fixed; inset: 0"></div>
<script>
  const [cover, under, move, runner, over] = ["cover", "under", "move", "runner", "over"]
    .map((id) => document.getElementById(id));
  const say = (text) => { document.querySelector("[role=status]").textContent = text; };
  cover.onclick = () => {
    over.hidden = false;
    setTimeout(() => { over.hidden = true; }, 500);
  };
  under.onclick = () => say(over.hidden ? "free" : "covered");
  move.onclick = () => runner.animate([{ translate: "0" }, { translate: "300px" }], 500);
  runner.onclick = () => say(runner.getAnimations().length === 0 ? "still" : "moving");
</script>`;

/** A box in a corner of a page that is longer than its window. */
const BOX = `<h1>Box</h1><div style="height: 2000px"></div>
<div style="position: absolute; left: 0; top: 0; width: 64px; height: 64px; background: teal"></div>`;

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
      case "GET /parts":
        return page("Parts", PARTS);
      case "GET /busy":
        return page("Busy", BUSY);
      case "GET /lost":
        return page("Lost", "<h1>Lost</h1>", 404);
      case "GET /slow":
        return page("Slow", '<h1>Slow</h1><img src="/slow.png" alt="">');
      case "GET /slow.png":
        // Longer than a test waits for a page.
        await sleep(Duration.seconds(6));
        throw new HttpError(404, "no image is there");
      case "GET /box":
        return page("Box", BOX);
      case "GET /rule":
        return await ruled(url.searchParams.get("rule") ?? "", url.searchParams.get("kind") ?? "");
      default:
        throw new HttpError(404, "no page is there");
    }
  },
};
