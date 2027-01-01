// What `mail.render` does with texts, addresses and styles that try to leave their place. The expected output is
// written by hand from the contract.
// @filename: main.ts
import { mail } from "rt:mail";
import { cases } from "./cases.tsx";

export async function run(): Promise<string> {
  const lines: string[] = [];
  for (const [name, element] of cases()) {
    const { html, text } = await mail.render(() => element, {});
    lines.push(`== ${name}`, html, "--", text);
  }
  return lines.join("\n");
}
// @filename: cases.tsx
import { mail } from "rt:mail";
import { type JSX, unsafeHTML } from "rt:ui";

const TITLE = "\"><style>p{color:pink}</style>";
const NESTED = "p { color: red }\n.a { &:hover { color: blue } }";
const TWO_STYLES = "<style>p { margin: 0 }</style><p STYLE='color:red' id=\"a\" style=\"color:blue\">a</p>";
const LONGER = "<title>İ <b></TITLE><p>after</p>";
const UNSEEN = "<p style=\"DISPLAY: NONE !important\">no</p><p>yes</p>";

export function cases(): [name: string, element: JSX.Element][] {
  return [
    ["a picture", <mail.Img src={"https://a.example/x.png\" onerror=\"alert(1)"} alt={"&lt;i> \"x\""} />],
    ["a program", <mail.Link href={" java\tscript:alert(1)"}>{"<script>x</script>"}</mail.Link>],
    [
      "another address",
      <mail.Link href={"https://evil.example/\" style=\"x"}>https://bank.example</mail.Link>,
    ],
    ["two lines", <mail.Link href={"https://a.example/\nBcc: b"}>go</mail.Link>],
    [
      "a style",
      <mail.Section background={"red\" onclick=\"x"} color="red;position:fixed" padding="1px}p{" align="center">
        a
      </mail.Section>,
    ],
    ["a width", <mail.Text padding="0;width:1px">{"</p><b>"}</mail.Text>],
    [
      "a title",
      <div title={TITLE}>
        <style>{NESTED}</style>
        <style media="print">{"p { color: black }"}</style>
        <p title={TITLE}>{TITLE}</p>
      </div>,
    ],
    ["two styles", <div>{unsafeHTML(TWO_STYLES)}</div>],
    ["not shown", <div>{unsafeHTML(UNSEEN)}</div>],
    ["a letter that is longer in small letters", <div>{unsafeHTML(LONGER)}</div>],
  ];
}
