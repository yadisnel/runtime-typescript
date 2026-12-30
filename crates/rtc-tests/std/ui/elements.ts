// The HTML of each form of JSX (042 FR-002, FR-009).
// @filename: main.ts
import { renderToString } from "rt:ui";
import { pages } from "./page.tsx";

export async function run(): Promise<string> {
  const lines: string[] = [];
  for (const page of pages()) {
    lines.push(await renderToString(page));
  }
  return lines.join("\n");
}
// @filename: page.tsx
import { type JSX, unsafeHTML } from "rt:ui";

interface CardProps {
  title: string;
  size?: number;
  children?: JSX.Element;
}

function Card({ title, size = 1, children }: CardProps): JSX.Element {
  return <section class="card" data-size={size}><h2>{title}</h2>{children}</section>;
}

function Empty(): JSX.Element {
  return null;
}

async function Late(props: { name: string }): Promise<JSX.Element> {
  await Promise.resolve();
  return <b>{props.name}</b>;
}

function Pair<T extends string | number>(props: { first: T; second: T }): JSX.Element {
  return <i>{props.first}{props.second}</i>;
}

/** A number of each width alone in its tag, and with others. */
function Numbers(props: { page: i32; last?: i32; bytes: i64 }): JSX.Element {
  const { page, last, bytes } = props;
  return <p><b>{page}</b><b>{last}</b><b>{bytes}</b>{page} of {last ?? page}, {bytes}</p>;
}

export function pages(): JSX.Element[] {
  const is = true;
  const none: string | undefined = undefined;
  const rest = { id: "r", title: "a \"b\"", hidden: true, tabIndex: 2, "data-of": 7 };
  const order: string[] = [];
  const note = (name: string): string => {
    order.push(name);
    return name;
  };
  return [
    <p>one</p>,
    <br />,
    <input type="checkbox" checked disabled={false} value={none} maxLength={5} />,
    <label htmlFor="a" className={is ? "x" : undefined}>Name</label>,
    <p>
      Two
      lines, <em>and</em>{" "}
      {1}{"a"}{true}{null}{undefined}{2.5}{10n}
    </p>,
    <ul>{["a", "b"].map((name) => <li>{name}</li>)}</ul>,
    <><Card title="One" size={3}>in <b>side</b></Card><Card title="Two" /></>,
    <div><Empty /><Late name="late" />after</div>,
    <Pair first="a" second="b" />,
    <Pair<number> first={1} second={2} />,
    <a {...rest} href="/x" title="last">t</a>,
    <div aria-hidden={false} draggable={true} contentEditable="false" data-on></div>,
    <pre>{"\n"}x</pre>,
    <svg viewBox="0 0 1 1"><circle cx={1} stroke-width={2} /></svg>,
    <script>{"let a = '</script>' < 1;"}</script>,
    <div style={{ fontSize: 12, zIndex: 3, color: undefined, lineHeight: 1.5 }}></div>,
    <div style="color: red">{unsafeHTML("<hr>")}</div>,
    <div id={note("1")} class={note("2")}>{note("3")}{note(order.join())}</div>,
    <button onClick={() => {}}>go</button>,
    <img src="a.png" alt="" />,
    <a href="https://example.com/?a=1&b=2">&copy; &lt;</a>,
    <Numbers page={2} bytes={9007199254740993} />,
    <Numbers page={2} last={3} bytes={0} />,
  ];
}
