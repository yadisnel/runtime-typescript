// 050 FR-004: `mail.render`, with its components, the rules of the `style` elements in each element, and the text.
// @filename: main.ts
import { mail } from "rt:mail";
import { Order, Plain, Reset, Sheet, Texts } from "./templates.tsx";

export async function run(): Promise<string> {
  const lines: string[] = [];
  const show = (name: string, { html, text }: { html: string; text: string }): void => {
    // The filler of a `Preview` is long.
    lines.push(`== ${name}`, html.replaceAll("&#847;&zwnj;&nbsp;", ""), "--", text);
  };
  show("reset", await mail.render(Reset, { url: "https://example.com/reset?a=1&b=2" }));
  const lamp = { name: "<b>Lamp</b> & \"co\"", price: 12 };
  show("order", await mail.render(Order, { who: "Ada", items: [lamp, { name: "Pen", price: 3 }] }));
  show("sheet", await mail.render(Sheet, { note: "x" }));
  show("texts", await mail.render(Texts, {}));
  show("unsafe", await mail.render(Reset, { url: "javascript:alert(1)" }));
  show("no table", await mail.render(Plain, { text: "a < b" }));
  return lines.join("\n");
}
// @filename: templates.tsx
import { mail } from "rt:mail";
import { type JSX, unsafeHTML } from "rt:ui";

export function Reset({ url }: { url: string }): JSX.Element {
  return (
    <mail.Email lang="en">
      <mail.Preview>Choose a new password</mail.Preview>
      <mail.Heading>Your password</mail.Heading>
      <mail.Text>Somebody asked for a new one.</mail.Text>
      <mail.Button href={url}>Choose a password</mail.Button>
      <mail.Hr />
      <mail.Text color="#6b7280" align="center">
        Or write to <mail.Link href="mailto:help@example.com">help@example.com</mail.Link>.
      </mail.Text>
    </mail.Email>
  );
}

interface Item {
  name: string;
  price: number;
}

/** A template that waits for something. */
export async function Order({ who, items }: { who: string; items: Item[] }): Promise<JSX.Element> {
  await Promise.resolve();
  return (
    <mail.Email>
      <mail.Img src="cid:logo" alt="Acme" width={120} height={32} />
      <mail.Heading level={2}>Thanks, {who}</mail.Heading>
      <mail.Section background="#f3f4f6" padding="16px">
        {items.map((item) => (
          <mail.Row>
            <mail.Column width="70%">{item.name}</mail.Column>
            <mail.Column width="30%" align="right" color="red;background:url(x)">{item.price} €</mail.Column>
          </mail.Row>
        ))}
      </mail.Section>
    </mail.Email>
  );
}

const RULES = `
  /* the order and the weight of the rules */
  p { color: red; margin: 0 }
  .note, #one { color: blue; padding: 1px !important }
  div > p.note { font-weight: 700 }
  #one { padding: 2px; background: url("data:image/png;base64,AA=="), #fff }
  h1 + p, h1 ~ p.note { margin-top: 4px }
  [data-kind="x"] b { color: green }
  a:hover { color: black }
  @media (max-width: 600px) { p { font-size: 20px !important } }
`;

export function Sheet({ note }: { note: string }): JSX.Element {
  return (
    <html>
      <head>
        <title>Sheet</title>
        <style>{RULES}</style>
      </head>
      <body>
        <div>
          <h1>Title</h1>
          <p title="a style=&quot;b&quot;">first</p>
          <p class="big note" id="one" style="color: gold; font-size: 9px">second</p>
        </div>
        <section data-kind={note}><b>third</b><br /><a href="#top">up</a></section>
      </body>
    </html>
  );
}

export function Texts(): JSX.Element {
  return (
    <div>
      <p>One   <b>bold</b>, <i>it</i>alic<br />and a line</p>
      <ul>
        <li>first</li>
        <li>second<ol><li>inner</li><li>last</li></ol></li>
      </ul>
      <pre>{"a  b\n  c"}</pre>
      <p hidden>not this</p>
      <div style="display: none"><div>nor</div> this</div>
      <p><a href="https://example.com">https://example.com</a> <a href="tel:+34600">call</a></p>
      <a href="https://example.com/a"><img src="/a.png" alt="A picture" /></a>
      <hr />
      {unsafeHTML("<p>&copy; 2026 &mdash; caf&eacute;&nbsp;&#8364; <!-- no --> 1 < 2</p>")}
    </div>
  );
}

export function Plain({ text }: { text: string }): JSX.Element {
  return <p>{text}</p>;
}
