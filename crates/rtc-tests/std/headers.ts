// `Headers` (021 FR-003).

function fails(run: () => unknown): string {
  try {
    run();
    return "nothing";
  } catch (error) {
    return error instanceof TypeError ? error.name : "another";
  }
}

function list(headers: Headers): string {
  return [...headers].map(([name, value]) => `${name}: ${value}`).join(" | ");
}

function using(): string[] {
  const headers = new Headers({ "Content-Type": "text/plain", Accept: " a\t" });
  const seen = [list(headers), headers.get("CONTENT-type") ?? "none", headers.get("nope") ?? "none"];
  headers.append("accept", "b");
  headers.append("X-One", "");
  seen.push(headers.get("Accept") ?? "none", `[${headers.get("x-one") ?? "none"}]`);
  headers.set("ACCEPT", "c");
  headers.set("Zed", "z");
  seen.push(list(headers), `${headers.has("zeD")} ${headers.has("y")}`);
  headers.delete("Zed");
  headers.delete("never");
  seen.push([...headers.keys()].join(), [...headers.values()].join());
  headers.forEach((value, name, parent) => {
    seen.push(`${name}=${value} ${parent === headers}`);
  });
  seen.push(headers.entries()[Symbol.toStringTag]);
  return seen;
}

function cookies(): string[] {
  const headers = new Headers([["Set-Cookie", "a=1"], ["b", "2"], ["set-cookie", "c=3; Path=/"], ["A", "0"]]);
  const seen = [headers.getSetCookie().join(" + "), headers.get("set-cookie") ?? "none", list(headers)];
  const copy = new Headers(headers);
  copy.set("set-cookie", "only");
  seen.push(list(copy), `${headers.getSetCookie().length}`);
  return seen;
}

function invalid(): string[] {
  const headers = new Headers();
  return [
    fails(() => new Headers({ "a b": "c" })),
    fails(() => headers.append("", "c")),
    fails(() => headers.get("ñ")),
    fails(() => {
      headers.set("a", "b\nc");
    }),
    fails(() => {
      headers.set("a", "\u0100");
    }),
    fails(() => {
      headers.set("!#$%&'*+-.^_`|~09azAZ", "\u00ff");
    }),
    list(headers),
  ];
}

export function run(): string {
  return [...using(), ...cookies(), ...invalid()].join("\n");
}
