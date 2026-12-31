// What a component knows of the address of its page while the server writes it.
// @std: ui/page, web/context
// @filename: main.ts
import { Ctx, HttpError } from "rt:http";
import { renderToString } from "rt:ui";
import { alone, moved, page } from "./page.tsx";

async function shown<P extends object>(url: string, params: P): Promise<string> {
  const ctx = Ctx.of(new Request(url), params);
  try {
    return await page(ctx);
  } catch (error) {
    return error instanceof HttpError ? `${error.status} ${error.message}` : String(error);
  }
}

/** The same for a request that the router has found the route of, where only the page has the parameters with their types. */
async function routed(url: string, pattern: string, texts: string[]): Promise<string> {
  const ctx = Ctx.of(new Request(url), {});
  ctx.route$(pattern, texts);
  return await page(ctx);
}

export async function run(): Promise<string> {
  const lines = [
    await routed("https://a.example/teams/red/7", "/teams/:team/:id", ["red", "7"]),
    await shown("https://a.example/teams/red%20one/7?page=2&tag=a&tag=b", { team: "red one", id: "7" }),
    await shown("https://a.example/teams/x/8", { team: "a&b=c", id: "8" }),
    await shown("https://a.example/teams/x/8?page=many", { team: "x", id: "8" }),
    await shown("https://a.example/", { team: "x", id: "none" }),
  ];
  try {
    lines.push(await renderToString(alone()));
  } catch (error) {
    lines.push(error instanceof Error ? `${error.code}: ${error.message}` : "another");
  }
  lines.push(await moved());
  return lines.join("\n");
}
// @filename: page.tsx
import type { Ctx } from "rt:http";
import { type JSX, navigate, useParams, usePathname, useRouter, useSearchParams } from "rt:ui";
import { drawn } from "rt:ui/page";

interface Search {
  page?: i64;
  tag?: string[];
}

function Here(): JSX.Element {
  const path = usePathname();
  const params = useParams<{ team: string; id: i64 }>();
  const search = useSearchParams<Search>();
  const { back } = useRouter();
  let says = "";
  try {
    back();
  } catch (error) {
    says = error instanceof Error ? error.message : "";
  }
  return (
    <p>
      {path()} {params().team} {params().id + 1} {search().page ?? 1} {(search().tag ?? []).join("+")} {says}
    </p>
  );
}

export async function moved(): Promise<string> {
  try {
    await navigate("/a", { replace: true });
    return "gone";
  } catch (error) {
    return error instanceof Error ? error.message : "another";
  }
}

export function alone(): JSX.Element {
  return <Here />;
}

export async function page(ctx: Ctx): Promise<string> {
  const response = await drawn(ctx, () => <Here />, []);
  return `${response.status} ${await response.text()}`;
}
