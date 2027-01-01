// The locale of a request: its cookie, then `Accept-Language`, then the one of the project; and the messages in
// the components of its page.
// @std: ui/page, web/context
// @filename: main.ts
import { Ctx } from "rt:http";
import { locale, setLocale } from "rt:i18n";
import { renderToString } from "rt:ui";
import { alone, kept, late, outside, page } from "./app.tsx";

type Headers = [string, string][];

function ctxOf(path: string, headers: Headers): Ctx {
  return Ctx.of(new Request(`https://a.example${path}`, { headers }), {});
}

function thrown(run: () => void): string {
  try {
    run();
    return "nothing";
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code} ${error.message}` : "another";
  }
}

function set(tag: string): string {
  const ctx = ctxOf("/", []);
  const failed = thrown(() => setLocale(ctx, tag));
  const cookie = ctx.answered(new Response("")).get("set-cookie") ?? "no cookie";
  return `${failed}, ${cookie.replace(/Expires=[^;]*/, "Expires=...")}, then ${locale(ctx)}`;
}

const SPANISH: [string, string] = ["accept-language", "xx, es-MX;q=0.9, fr;q=0.5"];

export async function run(): Promise<string> {
  const lines = [locale(), locale(ctxOf("/", [])), locale(ctxOf("/", [SPANISH]))];
  for (const cookie of ["fr", "es-u-nu-arab", "zz", "no-tag-", "cart", "es-a", "%", ""]) {
    const headers: Headers = [SPANISH, ["cookie", `locale=${cookie}`]];
    lines.push(`"${cookie}": ${locale(ctxOf("/", headers))}`);
  }
  // A header with what is no tag is read all the same.
  lines.push(locale(ctxOf("/", [["accept-language", "cart, es-a, *, 1;q=0.9, fr;q=0.5"]])));
  // Only the first ranges of a header are read.
  const long = `${"xx, ".repeat(70)}fr`;
  lines.push(locale(ctxOf("/", [["accept-language", long]])));
  // The path says nothing in a project without `i18n.routing`.
  lines.push(locale(ctxOf("/fr/cart", [SPANISH])));
  lines.push(set("fr"), set("zz"), set("no tag"));
  // Two pages at a time, each one in its own locale.
  const answers = await Promise.all([
    page(ctxOf("/", [SPANISH])),
    page(ctxOf("/", [])),
    late(ctxOf("/", [SPANISH])),
  ]);
  for (const answer of answers) {
    lines.push(await answer.text());
  }
  // What is kept of a component is of one locale.
  for (const headers of [[SPANISH], [], [SPANISH]]) {
    lines.push(await (await kept(ctxOf("/", headers))).text());
  }
  // What no request asks for is in the locale of the project.
  lines.push(await renderToString(alone()));
  lines.push(thrown(outside));
  return lines.join("\n");
}
// @filename: app.tsx
import type { Ctx } from "rt:http";
import { cachedComponent } from "rt:cache";
import { defineMessages, useT } from "rt:i18n";
import { island, type JSX } from "rt:ui";
import { Arriving, begun, drawn, Suspense } from "rt:ui/page";

const texts = defineMessages(
  { title: "Cart", items: "{count, plural, one {# item} other {# items}}", total: "{sum, number}" },
  {
    es: {
      title: "Cesta",
      items: "{count, plural, one {# artículo} other {# artículos}}",
      total: "{sum, number}",
    },
  },
);

function Items({ count }: { count: i32 }): JSX.Element {
  const t = useT(texts);
  return <p>{t("title")}: {t("items", { count })}</p>;
}

async function pause(): Promise<string> {
  await new Promise<void>((resolve) => {
    setTimeout(resolve, 5);
  });
  return "paused";
}

/** Its code of the browser has a file with its texts in each language. */
const LiveItems = island(
  Items,
  {},
  "/_a/rt.js#/_a/a.js#LiveItems#/_a/a.texts.js#es#/_a/a.es.js#fr#",
);

/** It has the locale of its page after its `await` too. */
async function Total({ sum }: { sum: f64 }): Promise<JSX.Element> {
  const t = useT(texts);
  await pause();
  return <b>{t("total", { sum })}</b>;
}

function content(): JSX.Element {
  return (
    <main>
      <Items count={1} />
      <Items count={2} />
      <Total sum={12345.5} />
      <LiveItems count={1} />
    </main>
  );
}

export function alone(): JSX.Element {
  return content();
}

export function page(ctx: Ctx): Promise<Response> {
  return drawn(ctx, () => <html><body>{content()}</body></html>, []);
}

const Kept = cachedComponent(({ count }: { count: i32 }) => (
  <div>
    <Items count={count} />
    <LiveItems count={count} />
  </div>
));

export function kept(ctx: Ctx): Promise<Response> {
  return drawn(ctx, () => <html><body><Kept count={1} /></body></html>, []);
}

/** The page whose components run when its headers have gone. */
export function late(ctx: Ctx): Promise<Response> {
  return begun(ctx, pause, (from) => (
    <html>
      <body>
        <Suspense fallback="wait">
          <Arriving from={from}>{() => content()}</Arriving>
        </Suspense>
      </body>
    </html>
  ), []);
}

export function outside(): void {
  useT(texts);
}
