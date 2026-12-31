// The nonce of the scripts and the styles that `render` writes: that of the request that it is given.
// @std: web/context, web/served
// @filename: main.ts
import { render, renderToString } from "rt:ui";
import { Ctx } from "rt:web/context";
import { Served } from "rt:web/served";
import { Fonts, Kept, Later, Scripts } from "./page.tsx";

/** A request whose nonce is known, and whether the program has read it. */
class Known extends Served {
  readonly #nonce: string;
  isRead = false;

  constructor(nonce: string) {
    super(0);
    this.#nonce = nonce;
  }

  override nonce(): string {
    this.isRead = true;
    return this.#nonce;
  }
}

function asked(served: Served): Ctx {
  return Ctx.received$(new Request("https://a.example/"), "127.0.0.1", served);
}

/** How many scripts and styles `html` has, and how many of them have the nonce `nonce`. */
function counted(html: string, nonce: string): string {
  const all = html.split(/<(?:script|style)\b/).length - 1;
  return `${html.split(` nonce="${nonce}"`).length - 1} of ${all}`;
}

async function failed(answer: Response): Promise<string> {
  try {
    return await answer.text();
  } catch (error) {
    return error instanceof Error ? `${error.code} ${error.message}` : "another error";
  }
}

export async function run(): Promise<string> {
  const served = new Known("one");
  const answer = render(Later(), { ctx: asked(served) });
  // The policy goes with the headers, before anybody reads the page.
  const lines = [`read before the page: ${served.isRead}`, await answer.text()];
  for (const page of [Scripts, Fonts, Kept, Kept]) {
    for (const stream of [true, false]) {
      const nonce = `n${lines.length}`;
      const html = await render(page(), { ctx: asked(new Known(nonce)), stream }).text();
      lines.push(counted(html, nonce));
    }
  }
  // A context of no server has no nonce, and what is for no browser has none either.
  const plain = await render(Scripts(), { ctx: Ctx.of(new Request("https://a.example/"), {}) }).text();
  lines.push(String(plain.includes("nonce")), String((await renderToString(Kept())).includes("nonce")));
  // Nothing of a page without its request has to run in the browser.
  lines.push(await render(Later()).text());
  for (const page of [Scripts, Fonts, Kept]) {
    lines.push(await failed(render(page())));
  }
  return lines.join("\n");
}
// @filename: page.tsx
import { cachedComponent } from "rt:cache";
import { Font, type JSX, Script, Suspense } from "rt:ui";

async function Late({ text }: { text: string }): Promise<JSX.Element> {
  await Promise.resolve();
  return <p>{text}</p>;
}

export function Later(): JSX.Element {
  return (
    <main>
      <Suspense fallback="wait"><Late text="first" /></Suspense>
      <Suspense fallback="wait"><Late text="second" /></Suspense>
    </main>
  );
}

export function Scripts(): JSX.Element {
  return (
    <main>
      <Script>{"first()"}</Script>
      <Script src="https://a.example/a.js" strategy="idle" />
      <Script strategy="beforeInteractive">{"second()"}</Script>
    </main>
  );
}

const FONT = { url: "/_a/inter.woff2", family: "Inter", weight: "400", style: "normal" };

export function Fonts(): JSX.Element {
  return <main><Font font={FONT} />text</main>;
}

const Card = cachedComponent((_props: { name: string }): JSX.Element => <section>{Scripts()}{Fonts()}</section>);

export function Kept(): JSX.Element {
  return <main><Card name="a" /></main>;
}
