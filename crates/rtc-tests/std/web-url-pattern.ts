// `URLPattern` (021 FR-004). The build compiles the literal ones: their regular expressions are in the program.
// @has: Foo$
const lines: string[] = [];
const out = (...values: readonly unknown[]): void => {
  lines.push(values.map(String).join(" "));
};

function failure(run: () => unknown): string {
  try {
    run();
  } catch (error) {
    if (error instanceof Error) {
      return error.name;
    }
  }
  return "no error";
}

function show(pattern: URLPattern): void {
  const { protocol, username, password, hostname, port, pathname, search, hash } = pattern;
  out(protocol, username, password, hostname, `[${port}]`, pathname, search, `[${hash}]`, pattern.hasRegExpGroups);
}

function groups(result: URLPatternResult | null): string {
  if (result === null) {
    return "no match";
  }
  const { hostname, pathname, search } = result;
  return [hostname, pathname, search].map(({ input, groups: found }) =>
    `${input} ${JSON.stringify(Object.entries(found).sort())}`
  ).join(" | ");
}

export function run(): string {
  const books = new URLPattern({ pathname: "/books/:id(\\d+)/:page?" });
  show(books);
  out(books.test("https://example.com/books/12"), books.test({ pathname: "/books/a" }));
  out(groups(books.exec("https://example.com/books/12/3?a=b")));
  out(groups(books.exec("https://example.com/books/12")), groups(books.exec("nothing")));

  const whole = new URLPattern("https://*.example.com:8080/a/*\\?q=:query#top");
  show(whole);
  out(groups(whole.exec("https://www.example.com:8080/a/b/c?q=x#top")));

  const from = new URLPattern("../c/:name.html", "https://example.com/a/b/");
  show(from);
  out(from.test("https://example.com/a/c/x.html"), from.test("/a/c/y.html", "https://example.com"));
  const result = from.exec("/a/c/y.html", "https://example.com");
  out(result?.inputs.length, result?.inputs.join(), result?.pathname.groups["name"]);

  const cased = new URLPattern({ pathname: "/Foo" }, { ignoreCase: true });
  out(cased.test({ pathname: "/fOO" }), new URLPattern({ pathname: "/Foo" }).test({ pathname: "/fOO" }));
  const both = new URLPattern("/Foo", "https://a.b", { ignoreCase: true });
  out(both.test("https://a.b/foo"), both.test("https://a.c/foo"));
  show(new URLPattern());
  show(new URLPattern({ hostname: "{sub.}?EXAMPLE.com", pathname: "/ñ/{a}*", port: "443", protocol: "https" }));
  show(new URLPattern("data\\:text/:kind"));

  out(failure(() => new URLPattern("/a")), failure(() => new URLPattern({ pathname: "/(a" })));
  out(failure(() => new URLPattern({ pathname: "/a" }, "https://a.b")));
  out(failure(() => books.test({ pathname: "/a" }, "https://a.b")));
  return lines.join("\n");
}
