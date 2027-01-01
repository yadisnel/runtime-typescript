// The cases of the serializer of html5lib that JSX can write: `serializer/core.test` of html5lib-tests, commit
// c5495c539ca8a79c3c5107f5f14010bcff9a35d5, with the attributes always in double
// quotes, and a carriage return as a reference, since a browser reads one that is written as it is as a line feed.
// @filename: main.ts
import { renderToString } from "rt:ui";
import { Characters, Script, Titled, Void } from "./page.tsx";

const VALUES = [
  "test \"with\" &quot;",
  "foo",
  "foo<bar",
  "foo=bar",
  "foo>bar",
  "foo\"bar",
  "foo'bar",
  "foo'bar\"baz",
  "foo bar",
  "foo\tbar",
  "foo\nbar",
  "foo\rbar",
  "foo\u000bbar",
  "foo\fbar",
];

export async function run(): Promise<string> {
  const lines: string[] = [];
  for (const title of VALUES) {
    lines.push(JSON.stringify(await renderToString(Titled({ title }))));
  }
  const text = "a<b>c&d";
  for (const element of [Void(), Characters({ text }), Script({ text })]) {
    lines.push(await renderToString(element));
  }
  return lines.join("\n");
}
// @filename: page.tsx
import type { JSX } from "rt:ui";

export function Titled({ title }: { title: string }): JSX.Element {
  return <span title={title}></span>;
}

export function Void(): JSX.Element {
  return <img />;
}

export function Characters({ text }: { text: string }): JSX.Element {
  return <>{text}</>;
}

export function Script({ text }: { text: string }): JSX.Element {
  return <script>{text}</script>;
}
