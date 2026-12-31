// `Form` with the token of its action: in a page that goes whole, and in a part that goes when the
// headers of the answer have gone.
// @std: http/functions, ui/page, web/context
// @filename: main.ts
import { Ctx } from "rt:http";
import { withFunctions } from "rt:http/functions";
import { renderToString } from "rt:ui";
import { join, open, save } from "./a.server.ts";
import { alone, held, late, lateJoins, joins, rendered, whole } from "./app.tsx";

function page(ctx: Ctx): Promise<Response> {
  switch (ctx.url.pathname) {
    case "/late":
      return late(ctx);
    case "/joins":
      return joins(ctx);
    case "/held":
      return held(ctx);
    case "/late-joins":
      return lateJoins(ctx);
    case "/rendered":
      return rendered(ctx);
    default:
      return whole(ctx);
  }
}

const app = withFunctions(
  [
    { name: "save", label: "a.server.ts#save", of: save },
    { name: "join", label: "a.server.ts#join", of: join },
    { name: "open", label: "a.server.ts#open", of: open },
  ],
  { fetch: (_, ctx) => page(ctx) },
);

// The compiler writes the code of the inputs and the outputs for an application.
export default app;

const KNOWN = "k".repeat(43);
const COOKIE = "__Host-rt-csrf";

/** The page at `path`, with `new` in the place of the token that it gives. */
async function shown(path: string, cookie: string | null): Promise<string> {
  const headers: [string, string][] = cookie === null ? [] : [["cookie", `${COOKIE}=${cookie}`]];
  const request = new Request(`https://a.example${path}`, { headers });
  const ctx = Ctx.of(request, {});
  const answer = await app.fetch(request, ctx);
  const set = ctx.answered(answer).get("set-cookie");
  const text = await answer.text();
  const token = ctx.cookies.get(COOKIE) ?? "none";
  const all = `${path} ${cookie === null ? "without" : "with"} a cookie, sets ${set}\n${text}`;
  return all.replaceAll(token, token === KNOWN ? "known" : "new");
}

/** Sends `body` as a browser without JavaScript does, and gives the page that it sees, and whether the result is gone. */
async function sent(path: string, body: string): Promise<string> {
  const headers: [string, string][] = [
    ["cookie", `${COOKIE}=${KNOWN}`],
    ["origin", "https://a.example"],
    ["referer", `https://a.example${path}`],
    ["accept", "text/html"],
    ["content-type", "application/x-www-form-urlencoded"],
  ];
  const url = "https://a.example/_rt/fn/join";
  const request = new Request(url, { method: "POST", headers, body: `${body}&rt-csrf=${KNOWN}` });
  const ctx = Ctx.of(request, {});
  const [kept = ""] = ctx.answered(await app.fetch(request, ctx)).getSetCookie();
  const [flash = ""] = kept.split(";");
  const next = new Request(`https://a.example${path}`, {
    headers: [["cookie", `${COOKIE}=${KNOWN}; ${flash}`]],
  });
  const seen = Ctx.of(next, {});
  const answer = await app.fetch(next, seen);
  const isGone = seen.answered(answer).getSetCookie().some((one) => one.startsWith("__Host-rt-flash=;"));
  const text = await answer.text();
  return `${path} ${body}, ${isGone ? "read" : "not read"}\n${text.replaceAll(KNOWN, "known")}`;
}

export async function run(): Promise<string> {
  const lines: string[] = [];
  for (const path of ["/whole", "/late"]) {
    // What is no token gets one.
    lines.push(await shown(path, null), await shown(path, KNOWN), await shown(path, "short"));
  }
  for (const path of ["/joins", "/late-joins"]) {
    lines.push(await sent(path, "email=ana&age=old&pass=x&news=yes&rt-form=two"));
  }
  lines.push(await sent("/joins", "email=taken&age=3&pass=x"));
  lines.push(await sent("/joins", "email=ana&age=3&pass=x"));
  // An island shows the state after the form that the browser sent, and tells its code of it.
  lines.push(await shown("/held", KNOWN));
  lines.push(await sent("/held", "email=taken&age=3&pass=x&rt-form=one"));
  lines.push(await sent("/held", "email=ana&age=3&pass=x"));
  // The headers of what `render` gives go before its forms are written.
  lines.push(await shown("/rendered", null), await shown("/rendered", KNOWN));
  lines.push(await sent("/rendered", "email=taken&age=3&pass=x"));
  try {
    lines.push(await renderToString(alone()));
  } catch (error) {
    lines.push(error instanceof Error ? `${error.code} ${error.message}` : "another error");
  }
  return lines.join("\n");
}
// @filename: a.server.ts
import { action, type Ctx, FnError, formAction } from "rt:http";

interface Join {
  email: string;
  age: i32;
  pass: string;
  news?: string;
}

export const join = formAction(async (_: Ctx, { email }: Join) => {
  if (email === "taken") {
    throw new FnError(409, "ERR_TAKEN", "Somebody has <this> email");
  }
  return email;
});

export const save = action((_: Ctx, input: { text: string }) => input.text);

export const open = action((_: Ctx, input: { text: string }) => input.text, { csrf: false });
// @filename: app.tsx
import type { ActionResult, Ctx } from "rt:http";
import { Field, Form, island, type JSX, render, useActionState } from "rt:ui";
import { Arriving, begun, drawn, Suspense } from "rt:ui/page";
import { join, open, save } from "./a.server.ts";

export function alone(): JSX.Element {
  return <Form action={save}>Save</Form>;
}

function forms(): JSX.Element {
  return (
    <main>
      <Form action={save} class="wide" encType="multipart/form-data" noValidate aria-label="Note &amp; more">
        <input name="text" />
        <button>Save</button>
      </Form>
      <Form action={save}>Again</Form>
      <Form action={open}>Open</Form>
    </main>
  );
}

export function whole(ctx: Ctx): Promise<Response> {
  return drawn(ctx, () => <html><body>{forms()}</body></html>, []);
}

function nothing(): ActionResult<string> | null {
  return null;
}

function Joining(): JSX.Element {
  const [last] = useActionState(join, nothing());
  const [who] = useActionState(join, "nobody", (before, result) => result.ok ? result.value : `not ${before}`);
  return (
    <section>
      <output>{who()}, {last() === null ? "nothing" : last()?.ok === true ? "right" : "wrong"}</output>
      <Form action={join} id="one"><Field name="email" label="Email" /></Form>
    </section>
  );
}

const Held = island(Joining, {}, "/_a/rt.js#/_a/a.js#Held");

export function held(ctx: Ctx): Promise<Response> {
  return drawn(ctx, () => <html><body><Held /></body></html>, []);
}

async function load(): Promise<string> {
  await new Promise<void>((resolve) => {
    setTimeout(resolve, 5);
  });
  return "loaded";
}

function pair(): JSX.Element {
  return (
    <main>
      <Form action={join}><Field name="email" label="Email" value="first" autoComplete="email" required /></Form>
      <Form action={join} id="two">
        <Field name="email" label="Email" type="email" value="first" id="mail" />
        <Field name="age" label="Age" aria-describedby="note">In years</Field>
        <Field name="pass" label="Password" type="password" />
        <Field name="news" label="News" type="checkbox" value="yes" />
        <Field name="terms" label="Terms" type="checkbox" checked />
      </Form>
    </main>
  );
}

export function joins(ctx: Ctx): Promise<Response> {
  return drawn(ctx, () => <html><body>{pair()}</body></html>, []);
}

export async function rendered(ctx: Ctx): Promise<Response> {
  return render(<main><Form action={join}>Join</Form></main>, { ctx });
}

export function late(ctx: Ctx): Promise<Response> {
  return delayed(ctx, forms);
}

export function lateJoins(ctx: Ctx): Promise<Response> {
  return delayed(ctx, pair);
}

function delayed(ctx: Ctx, content: () => JSX.Element): Promise<Response> {
  return begun(ctx, load, (from) => (
    <html>
      <body>
        <Suspense fallback="wait">
          <Arriving from={from}>{() => content()}</Arriving>
        </Suspense>
      </body>
    </html>
  ), []);
}
