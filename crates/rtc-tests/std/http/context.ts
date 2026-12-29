// `Ctx`: what it gives of a request, and the answers it makes.
import { Ctx } from "rt:http";

const PAGE = "https://a.example/shop/item?id=7&id=8";

async function shown(answer: Response): Promise<string> {
  const headers = [...answer.headers].map(([name, value]) => `${name}=${value}`).join("|");
  return `${answer.status} [${headers}] ${await answer.text()}`;
}

function refused(make: () => unknown): string {
  try {
    make();
    return "none";
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code ?? ""}` : "another";
  }
}

async function answers(ctx: Ctx): Promise<string[]> {
  return [
    await shown(ctx.json({ id: 7, tags: ["a"] })),
    await shown(ctx.json([1], { status: 201, headers: { "Content-Type": "application/problem+json" } })),
    await shown(ctx.text("ñ")),
    await shown(ctx.html("<p>", { status: 202, headers: [["x-a", "1"]] })),
    await shown(ctx.redirect("../other page?q=ñ")),
    await shown(ctx.redirect(new URL("https://b.example"), 308, { hosts: ["b.example"] })),
    await shown(ctx.notFound()),
    await shown(ctx.status(204)),
    await shown(ctx.status(418, "tea")),
  ];
}

export async function run(): Promise<string> {
  const request = new Request(PAGE, { method: "POST", body: "x", headers: { cookie: "id=1", "x-b": "2" } });
  const ctx = Ctx.of(request, { item: "one" });
  const out = [
    `${ctx.method} ${ctx.url.pathname} ${ctx.url.searchParams.getAll("id").join()} ${ctx.url === ctx.url}`,
    `${ctx.params.item} ${ctx.headers.get("x-b")} ${ctx.cookies.get("id")} ${ctx.req === request}`,
    ...(await answers(ctx)),
    refused(() => ctx.json(undefined)),
    refused(() => ctx.redirect("http://[")),
    refused(() => ctx.redirect("https://b.example/")),
    refused(() => ctx.redirect("/\\\\b.example/a", 303, { hosts: ["c.example"] })),
    refused(() => ctx.redirect("javascript:alert(1)", 303, { hosts: [""] })),
    refused(() => ctx.status(99)),
    refused(() => ctx.header("a b", "1")),
  ];

  ctx.header("Content-Type", "text/csv");
  ctx.header("content-type", "text/markdown");
  ctx.header("Vary", "Accept");
  ctx.header("Vary", "Origin");
  ctx.cookies.set("id", "2");
  const answer = new Response("# Title", { headers: { vary: "Cookie" } });
  for (const [name, value] of ctx.answered(answer)) {
    out.push(`${name}: ${value}`);
  }
  out.push([...answer.headers].map(([name]) => name).join());
  return out.join("\n");
}
