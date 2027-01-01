// The values of a page cannot end the place where they are.
// @filename: main.ts
import { renderToString } from "rt:ui";
import { Attributes, Scripts, Styles, Texts, Urls } from "./page.tsx";

const TEXTS = [
  "<script>alert(1)</script>",
  "\"><img src=x onerror=alert(1)>",
  "' onmouseover='alert(1)",
  "</textarea><svg/onload=alert(1)>",
  "&lt;b&gt; & <!-- -->",
  "]]><b>",
  "a\r\nb",
];

const URLS = [
  "/a?b=1&c=\"2\"",
  "https://example.com/",
  "javascript:alert(1)",
  "JaVaScRiPt:alert(1)",
  " \u0001java\nscript:alert(1)",
  "java\tscript:alert(1)",
  "vbscript:x",
  "data:text/html,<script>alert(1)</script>",
  "data:image/png;base64,AA==",
  "data:text/javascript,alert(1)",
  "//example.com/javascript:x",
  "?javascript:x",
];

const STYLES = [
  "red",
  "red;background:url(//x)",
  "url(javascript:x)",
  "}</style><script>",
  "a\nb",
  "\"x\"",
  "linear-gradient(red, blue)",
  "\"\\201C\"",
  "image-set(\"//x\" 1x)",
  "-webkit-image-set(\"//x\" 1x)",
  "src(\"//x\")",
  "u\\72l(//x)",
  "\\55 RL(//x)",
];

const SCRIPTS: [string, string][] = [
  ["</script>", "<!--<script>"],
  ["<", "/script><b>"],
  ["<!", "--"],
  ["a <", " b"],
];

export async function run(): Promise<string> {
  const lines: string[] = [];
  for (const text of TEXTS) {
    lines.push(await renderToString(Texts({ text })), await renderToString(Attributes({ text })));
  }
  for (const url of URLS) {
    lines.push(await renderToString(Urls({ url })));
  }
  for (const value of STYLES) {
    lines.push(await renderToString(Styles({ value })));
  }
  for (const [first, second] of SCRIPTS) {
    lines.push(await renderToString(Scripts({ first, second })));
  }
  return lines.join("\n");
}
// @filename: page.tsx
import type { JSX } from "rt:ui";

export function Texts({ text }: { text: string }): JSX.Element {
  return <p>{text}<textarea>{text}</textarea></p>;
}

export function Attributes({ text }: { text: string }): JSX.Element {
  return <p title={text} data-x={text}>a</p>;
}

export function Urls({ url }: { url: string }): JSX.Element {
  return (
    <>
      <a href={url}>a</a>
      <img src={url} srcSet={`${url} 2x`} />
      <form action={url}></form>
      <svg><animate to={url} /></svg>
    </>
  );
}

export function Scripts({ first, second }: { first: string; second: string }): JSX.Element {
  return <script>{first}<>{second}</>;</script>;
}

export function Styles({ value }: { value: string }): JSX.Element {
  return <i style={{ color: value, backgroundColor: value }}>a</i>;
}
