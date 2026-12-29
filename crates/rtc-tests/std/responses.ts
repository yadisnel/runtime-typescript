// `Response` (014 FR-003 and FR-004, 021 FR-003).

interface User {
  id: number;
  name: string;
  tags?: string[];
}

function kind(make: () => unknown): string {
  try {
    make();
    return "none";
  } catch (error) {
    return error instanceof Error ? error.name : "another";
  }
}

async function shown(response: Response): Promise<string> {
  const { status, statusText, ok, type, redirected, url } = response;
  const headers = [...response.headers].map(([name, value]) => `${name}=${value}`).join(";");
  const text = await response.text();
  return [status, statusText, ok, type, redirected, `<${url}>`, headers, text, response.bodyUsed].join(" ");
}

export async function run(): Promise<string> {
  const user: User = { id: 7, name: "Ana \"ñ\"" };
  const lines = [
    await shown(new Response()),
    await shown(new Response("Hello")),
    await shown(new Response("")),
    await shown(new Response(null, { status: 204 })),
    await shown(new Response("Not found", { status: 404, statusText: "Not Found", headers: { "X-A": "1" } })),
    await shown(new Response("<p>", { headers: { "content-type": "text/html" } })),
    await shown(new Response(new URLSearchParams([["a", "1"], ["b", "x y"]]))),
    await shown(new Response("x", { status: 299.9 })),
    await shown(Response.json(user)),
    await shown(Response.json({ message: "Hello" }, { status: 201 })),
    await shown(Response.json([1, null, "a"], { headers: { "content-type": "application/problem+json" } })),
    await shown(Response.json(null)),
    await shown(Response.error()),
    await shown(Response.redirect("http://EXAMPLE.com/a")),
    await shown(Response.redirect(new URL("http://example.com/b"), 308)),
  ];
  const response = Response.json(user, { status: 202 });
  const copy = response.clone();
  lines.push(JSON.stringify(await response.json()), kind(() => response.clone()), await shown(copy));
  try {
    await response.text();
  } catch (error) {
    lines.push(error instanceof TypeError ? "read once" : "another");
  }
  for (const status of [199, 600, 0, NaN]) {
    lines.push(`${status}: ${kind(() => new Response(null, { status }))}`);
  }
  lines.push(kind(() => new Response("", { status: 304 })), kind(() => new Response(null, { statusText: "a\nb" })));
  lines.push(kind(() => Response.redirect("/a")), kind(() => Response.json(undefined)));
  return lines.join("\n");
}
