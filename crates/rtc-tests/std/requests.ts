// `Request` (014 FR-003, 021 FR-003).

const HOST = "http://example.com/";

function kind(make: () => unknown): string {
  try {
    make();
    return "none";
  } catch (error) {
    return error instanceof Error ? error.name : "another";
  }
}

async function failure(wait: Promise<unknown>): Promise<string> {
  try {
    await wait;
    return "none";
  } catch (error) {
    return error instanceof Error ? error.name : "another";
  }
}

function shown(request: Request): string {
  return [request.method, request.url, request.headers.get("content-type") ?? "-", request.bodyUsed].join(" ");
}

export async function run(): Promise<string> {
  const lines: string[] = [];
  lines.push(shown(new Request("http://EXAMPLE.com")));
  lines.push(shown(new Request(new URL("/a?b=c", HOST), { method: "delete" })));
  lines.push(shown(new Request(HOST, { method: "patch", body: "x" })));
  lines.push(shown(new Request(HOST, { method: "post", body: new URLSearchParams("a=1&b=x y") })));

  const typed = new Request(HOST, { method: "PUT", body: "[1]", headers: { "Content-Type": "application/json" } });
  lines.push(shown(typed));
  const copy = typed.clone();
  lines.push(JSON.stringify(await typed.json()), shown(typed), shown(copy));
  lines.push(await failure(typed.text()), kind(() => typed.clone()), await copy.text());

  const empty = new Request(HOST);
  lines.push(`[${await empty.text()}] [${await empty.text()}] ${empty.bodyUsed} ${await failure(empty.json())}`);

  const first = new Request(HOST, { method: "POST", body: "\ufeffone \ud800", headers: [["x-a", "1"]] });
  const second = new Request(first, { headers: [["x-b", "2"]] });
  lines.push(`${first.bodyUsed} ${second.bodyUsed} ${second.headers.has("x-a")} ${second.headers.get("X-B")}`);
  lines.push(await second.text(), kind(() => new Request(first)), kind(() => new Request(second)));
  const third = new Request(second, { method: "POST", body: "new" });
  lines.push(await third.text());

  for (const method of ["", "a b", "trace", "CONNECT", "Track", "ok"]) {
    lines.push(`${method}: ${kind(() => new Request(HOST, { method }))}`);
  }
  lines.push(kind(() => new Request("/a")), kind(() => new Request("http://a:b@example.com/")));
  lines.push(kind(() => new Request(HOST, { body: "x" })), kind(() => new Request(HOST, { method: "HEAD", body: "" })));
  return lines.join("\n");
}
