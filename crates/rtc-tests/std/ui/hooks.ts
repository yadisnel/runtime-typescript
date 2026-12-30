// What the hooks of an island give while the server writes it (043 FR-001, 044 FR-015).
// @std: ui/page, web/context
// @filename: main.ts
import { Ctx } from "rt:http";
import { renderToString } from "rt:ui";
import { alone, page } from "./page.tsx";

export async function run(): Promise<string> {
  const ctx = Ctx.of(new Request("https://a.example/ada"), {});
  const lines = [await page(ctx)];
  try {
    lines.push(await renderToString(alone()));
  } catch (error) {
    lines.push(error instanceof Error ? `${error.code}: ${error.message}` : "another");
  }
  return lines.join("\n");
}
// @filename: page.tsx
import { action, type Ctx, formAction, query } from "rt:http";
import {
  type JSX,
  signal,
  Suspense,
  useAction,
  useActionState,
  useFormStatus,
  useOptimistic,
  useQuery,
} from "rt:ui";
import { drawn } from "rt:ui/page";

const greeting = query((ctx, name: string) => `${name} at ${ctx.url.pathname}`);
const rename = action((_ctx, name: string) => name.trim());
const join = formAction(async (_ctx, input: { email: string }) => input.email);

function Greeting(): JSX.Element {
  const [name] = signal("Ada");
  const [text, { loading }] = useQuery(greeting, name);
  return <p>{text()} {loading() ? "waits" : "there"}</p>;
}

function Named(): JSX.Element {
  const [name, submit, pending] = useActionState(rename, "none", (before, now) => `${before} ${now}`);
  const [joined] = useActionState(join, "nobody", (before, result) => result.ok ? result.value : before);
  const [shown, add] = useOptimistic(name, (now: string, more: string) => now + more);
  const { pending: isSent, data, method } = useFormStatus();
  const [, { pending: isCalled, result }] = useAction(rename);
  let says = "";
  try {
    add("more");
  } catch (error) {
    says = error instanceof Error ? error.message : "";
  }
  return (
    <form
      onSubmit={() => {
        void submit("Ada");
        void submit(new FormData());
      }}
    >
      {name()} {shown()} {joined()} {String(pending())} {String(isSent())} {String(data())} "{method()}"
      {String(isCalled())} {String(result())} {says}
    </form>
  );
}

export async function page(ctx: Ctx): Promise<string> {
  const all = (): JSX.Element => (
    <main>
      <Suspense fallback="wait"><Greeting /></Suspense>
      <Named />
    </main>
  );
  const response = await drawn(ctx, all, []);
  return await response.text();
}

export function alone(): JSX.Element {
  return <Greeting />;
}
