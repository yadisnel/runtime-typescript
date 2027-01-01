// `URL` and `URLSearchParams`.

function fails(run: () => unknown): string {
  try {
    run();
    return "nothing";
  } catch (error) {
    return error instanceof TypeError
      ? `${error.name} ${error.message} ${error.code ?? ""}`
      : "another";
  }
}

function parts(url: URL): string {
  return [
    url.href,
    url.origin,
    url.protocol,
    url.username,
    url.password,
    url.host,
    url.hostname,
    url.port,
    url.pathname,
    url.search,
    url.hash,
  ].join(" | ");
}

function reading(): string[] {
  const base = new URL("https://user:pass@Example.com:8080/a/b/../c?x=1&y=2#top");
  return [
    parts(base),
    parts(new URL("../d?z", base)),
    parts(new URL("//other.org", base.href)),
    parts(new URL("file:///C:/a/../b")),
    parts(new URL("data:text/plain,hello world")),
    parts(new URL("http://[::1]:80/ñ?ñ#ñ")),
    parts(new URL("https://español.example/")),
    `${base}`,
    base.toJSON(),
    JSON.stringify({ base }),
    `${URL.canParse("nope")} ${URL.canParse("nope", "https://a.b")} ${URL.canParse("/x", base)}`,
    `${URL.parse("nope")?.href ?? "none"} ${URL.parse("/x", base)?.pathname ?? "none"}`,
    fails(() => new URL("nope")),
    fails(() => new URL("/x", "nope")),
  ];
}

function writing(): string[] {
  const url = new URL("https://example.com/a?b=c#d");
  const seen: string[] = [];
  url.protocol = "http";
  url.username = "me@";
  url.password = "a:b";
  seen.push(url.href);
  url.host = "other.org:81";
  seen.push(url.host);
  url.hostname = "third.net";
  url.port = "80";
  seen.push(url.href);
  url.port = "abc";
  url.pathname = "/x y/../z";
  url.search = "q=1 2";
  url.hash = "";
  seen.push(url.href);
  url.search = "";
  seen.push(url.href);
  url.href = "https://last.dev/p?k=v";
  seen.push(parts(url));
  seen.push(fails(() => {
    url.href = "nope";
  }));
  seen.push(url.href);
  return seen;
}

function together(): string[] {
  const url = new URL("https://example.com/?a=1&b=2%20x&a=3");
  const params = url.searchParams;
  const seen = [`${params === url.searchParams} ${params.size}`];
  params.append("c", "ñ &=+");
  seen.push(url.href);
  params.delete("a");
  seen.push(url.search);
  url.search = "?z=9&y=8";
  seen.push(`${params.toString()} ${params.get("z") ?? "none"} ${params.get("a") ?? "none"}`);
  params.sort();
  seen.push(url.href);
  params.delete("y");
  params.delete("z");
  seen.push(url.href);
  url.href = "https://example.com/?new=yes";
  seen.push(params.toString());
  return seen;
}

function searching(): string[] {
  const params = new URLSearchParams("?a=1&b=2&a=3&&c&=d&e=%zz%C3%B1");
  const seen = [params.toString(), `${params.size}`];
  seen.push(
    `${params.getAll("a").join()} ${params.getAll("no").length} ${params.has("a", "3")} ${params.has("a", "4")}`,
  );
  params.set("a", "9");
  params.set("new", "n");
  params.delete("b", "7");
  params.delete("b", "2");
  seen.push(params.toString());
  for (const [name, value] of params) {
    seen.push(`${name}=>${value}`);
  }
  seen.push(
    [...params.keys()].join(),
    [...params.values()].join(),
    `${[...params.entries()].length}`,
  );
  params.forEach((value, name, parent) => {
    seen.push(`${name}:${value}:${parent === params}`);
  });
  const step = params.entries();
  seen.push(`${step.next().done} ${step[Symbol.toStringTag]}`);
  return seen;
}

function making(): string[] {
  const copied = new URLSearchParams([["a", "1"], ["b", "x y"], ["a", "*-._~"]]);
  const copy = new URLSearchParams(copied);
  copy.append("c", "3");
  const sorted = new URLSearchParams("z=1&\u{1f600}=2&\uff5e=3&a=4&z=0");
  sorted.sort();
  return [
    copied.toString(),
    copy.toString(),
    new URLSearchParams({ q: "é", page: "2" }).toString(),
    new URLSearchParams().toString(),
    new URLSearchParams("a=\ud800").toString(),
    [...sorted.keys()].join(),
    [...sorted.values()].join(),
    new URLSearchParams(copied.entries().filter(([name]) => name === "a").toArray()).toString(),
  ];
}

/** Half of a pair of surrogates is the same name when it is written and when it is asked for. */
function halves(): string[] {
  const params = new URLSearchParams();
  params.append("\ud83d", "one");
  params.append("\ud83d", "\udc00");
  const seen = [
    `${params.get("\ud83d")} ${params.getAll("\ud83d").length} ${params.has("\ud83d", "\udc00")}`,
  ];
  params.delete("\ud83d", "\udc00");
  seen.push(params.toString());
  params.set("\ud83d", "two");
  seen.push(params.toString());
  params.delete("\ud83d");
  seen.push(`${params.size}`);
  return seen;
}

export function run(): string {
  return [...reading(), ...writing(), ...together(), ...searching(), ...making(), ...halves()].join(
    "\n",
  );
}
