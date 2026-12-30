// `draftMode` (066 FR-009): who has its cookie goes around the cache, and nobody else sees what it gets.
// @std: web/drafts
// @filename: main.ts
import { cached, draftMode } from "rt:cache";
import { Ctx } from "rt:http";
import { drafts } from "rt:web/drafts";
import { html } from "./part.tsx";

let version = 0;
const post = cached(async (id: number) => {
  version += 1;
  return `${id} v${version}`;
});

function asked(cookie: string): Ctx {
  return Ctx.of(new Request("https://a.example/", { headers: { cookie } }), {});
}

/** What two calls give to the request of `ctx`. */
async function seen(ctx: Ctx): Promise<string> {
  const end = drafts.begin?.(ctx);
  const text = `${await post(1)}, ${await post(1)}, ${await html()}, ${await html()}`;
  end?.();
  return `${draftMode(ctx).isEnabled} ${text}`;
}

export async function run(): Promise<string> {
  const lines = [await seen(asked("a=1"))];
  const editor = asked("");
  draftMode(editor).enable();
  const [given = ""] = editor.answered(new Response(null)).getSetCookie();
  const [cookie = "", ...attributes] = given.split("; ");
  lines.push(`${cookie.split("=")[0] ?? ""}; ${attributes.join("; ")}`);
  lines.push(await seen(asked(cookie)), await seen(asked("a=1")));
  // One that the program has not sealed is worth nothing.
  lines.push(await seen(asked("__Host-rt-draft=draft")));
  const leaving = asked(cookie);
  draftMode(leaving).disable();
  lines.push(leaving.answered(new Response(null)).getSetCookie().join().split("; ")[0] ?? "");
  return lines.join("\n");
}
// @filename: part.tsx
import { cachedComponent } from "rt:cache";
import { type JSX, renderToString } from "rt:ui";

let version = 0;

function Part(_: { name: string }): JSX.Element {
  version += 1;
  return <b>v{version}</b>;
}

const Kept = cachedComponent(Part);

export async function html(): Promise<string> {
  return await renderToString(<Kept name="part" />);
}
