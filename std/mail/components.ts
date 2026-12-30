// The components of a message (050 FR-004). Its HTML has tables and `style` attributes, which every mail client shows. Those
// of Outlook for Windows also need attributes that HTML no longer has, so the tags are written here and not in JSX.

import { declaration, escapedValue, safeUrl } from "../ui/escape.ts";
import { type Element, Html, type Output } from "../ui/html.ts";

/** How a component of a message looks. The values are those of CSS. */
export interface EmailStyle {
  color?: string;
  background?: string;
  /** The space inside, as `"12px 24px"`. */
  padding?: string;
  align?: "left" | "center" | "right";
}

type Declarations = readonly (readonly [name: string, value: string | undefined])[];

const FONT = "Arial,Helvetica,sans-serif";
const WIDTH = "600";
const INK = "#1f2937";
const WHITE = "#ffffff";
const LINE = "#e5e7eb";
const NO_SPACE = "0";
/** The size and the height of the lines of each level of a heading. */
const HEADINGS = { 1: ["28px", "36px"], 2: ["22px", "30px"], 3: ["18px", "26px"] } as const;
/** A client shows the start of the message in the list: these characters, which take no room, keep the rest out of it. */
const FILLER = "&#847;&zwnj;&nbsp;";
const FILLER_COUNT = 90;
const TABLE = "<table role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\"";

/** The value as CSS takes it, or an empty text when it could end its declaration. */
function checked(name: string, value: string | undefined): string {
  return value === undefined ? "" : declaration(name, value);
}

function attribute(name: string, value: string | undefined): string {
  return value === undefined ? "" : ` ${name}="${escapedValue(value)}"`;
}

function style(declarations: Declarations): string {
  const text = declarations.map(([name, value]) => checked(name, value)).join("");
  return text === "" ? "" : attribute("style", text);
}

/** The background as an attribute, for the clients that read no style. */
function background(value: string | undefined): string {
  return checked("background-color", value) === "" ? "" : attribute("bgcolor", value);
}

/** What `EmailStyle` says, over what the component has without it. */
function looks({ color, background: behind, padding, align }: EmailStyle): Declarations {
  return [
    ["color", color],
    ["background-color", behind],
    ["padding", padding],
    ["text-align", align],
  ];
}

/** An element with `start` before what is inside it and `end` after it. */
function around(start: string, children: Element, end: string): Element {
  return new Html((to: Output) => {
    to.raw(start);
    to.element(children);
    to.raw(end);
  });
}

/**
 * The document of a message, with its content in a column of 600 pixels.
 * @example
 * ```ts
 * function Welcome({ name }: { name: string }) {
 *   return <mail.Email lang="en"><mail.Text>Hello, {name}</mail.Text></mail.Email>;
 * }
 * const { text } = await mail.render(Welcome, { name: "Ada" });
 * console.log(text); // Hello, Ada
 * ```
 */
export function Email({ lang, children }: { lang?: string; children: Element }): Element {
  const head =
    `<html${attribute("lang", lang)}><head><meta charset="utf-8">` +
    "<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">" +
    "<meta name=\"x-apple-disable-message-reformatting\"></head>";
  const body = style([["margin", NO_SPACE], ["padding", NO_SPACE], ["width", "100%"]]);
  const column = style([["width", "100%"], ["max-width", `${WIDTH}px`]]);
  const cell = style([
    ["color", INK],
    ["font-family", FONT],
    ["font-size", "16px"],
    ["line-height", "24px"],
    ["text-align", "left"],
  ]);
  return around(
    `${head}<body${body}>${TABLE} width="100%"><tbody><tr><td align="center">` +
      `${TABLE} width="${WIDTH}"${column}><tbody><tr><td${cell}>`,
    children,
    "</td></tr></tbody></table></td></tr></tbody></table></body></html>",
  );
}

/**
 * A part of a message as wide as it.
 * @example
 * ```ts
 * const total = <mail.Section background="#f3f4f6" padding="16px">Total: 12 €</mail.Section>;
 * ```
 */
export function Section({ children, ...given }: { children: Element } & EmailStyle): Element {
  const look = style(looks(given));
  return around(
    `${TABLE} width="100%"><tbody><tr><td${attribute("align", given.align)}${background(given.background)}${look}>`,
    children,
    "</td></tr></tbody></table>",
  );
}

/**
 * Columns side by side: what is inside it are `Column`.
 * @example
 * ```ts
 * const price = (
 *   <mail.Row>
 *     <mail.Column width="70%">Book</mail.Column>
 *     <mail.Column width="30%" align="right">12 €</mail.Column>
 *   </mail.Row>
 * );
 * ```
 */
export function Row({ children, ...given }: { children: Element } & EmailStyle): Element {
  const look = style([["color", given.color], ["background-color", given.background]]);
  return around(
    `${TABLE} width="100%"><tbody><tr${attribute("align", given.align)}${background(given.background)}${look}>`,
    children,
    "</tr></tbody></table>",
  );
}

/**
 * A column of a `Row`. Without a width, the columns share the room.
 * @example
 * ```ts
 * const cells = <mail.Row><mail.Column>One</mail.Column><mail.Column>Two</mail.Column></mail.Row>;
 * ```
 */
export function Column({ children, width, ...given }: {
  children: Element;
  width?: string;
} & EmailStyle): Element {
  const hasWidth = checked("width", width) !== "";
  const look = style([["width", width], ...looks(given)]);
  return around(
    `<td valign="top"${hasWidth ? attribute("width", width) : ""}${attribute("align", given.align)}${background(given.background)}${look}>`,
    children,
    "</td>",
  );
}

/**
 * A paragraph.
 * @example
 * ```ts
 * const note = <mail.Text color="#6b7280">We write once a month.</mail.Text>;
 * ```
 */
export function Text({ children, ...given }: { children: Element } & EmailStyle): Element {
  const look = style([["margin", "0 0 16px"], ...looks(given)]);
  return around(`<p${look}>`, children, "</p>");
}

/**
 * A title of level 1, 2 or 3; 1 without `level`.
 * @example
 * ```ts
 * const title = <mail.Heading level={2}>Your order</mail.Heading>;
 * ```
 */
export function Heading({ children, level = 1, ...given }: {
  children: Element;
  level?: 1 | 2 | 3;
} & EmailStyle): Element {
  const [size, height] = HEADINGS[level];
  const look = style([
    ["margin", "0 0 16px"],
    ["font-size", size],
    ["line-height", height],
    ["font-weight", "700"],
    ...looks(given),
  ]);
  return around(`<h${level}${look}>`, children, `</h${level}>`);
}

/**
 * A link that looks like a button.
 * @example
 * ```ts
 * const start = <mail.Button href="https://example.com/start" background="#4f46e5">Start</mail.Button>;
 * ```
 */
export function Button({ href, children, ...given }: {
  href: string;
  children: string;
} & EmailStyle): Element {
  const { color = WHITE, background: behind = INK, padding = "12px 24px", align } = given;
  const cell = style([["background-color", behind], ["border-radius", "4px"]]);
  const link = style([
    ["display", "inline-block"],
    ["color", color],
    ["padding", padding],
    ["font-weight", "700"],
    ["text-decoration", "none"],
  ]);
  return around(
    `${TABLE}${attribute("align", align)}><tbody><tr><td align="center"${background(behind)}${cell}>` +
      `<a${attribute("href", safeUrl(href, false))} target="_blank"${link}>`,
    children,
    "</a></td></tr></tbody></table>",
  );
}

/**
 * A link inside a text.
 * @example
 * ```ts
 * const help = <mail.Link href="https://example.com/help">Help</mail.Link>;
 * ```
 */
export function Link({ href, children, ...given }: {
  href: string;
  children: Element;
} & EmailStyle): Element {
  const look = style([["text-decoration", "underline"], ...looks(given)]);
  const start = `<a${attribute("href", safeUrl(href, false))} target="_blank"${look}>`;
  return around(start, children, "</a>");
}

/**
 * A picture. `src` is an address of the web, or `cid:` with the `cid` of a file of the message.
 * @example
 * ```ts
 * const logo = <mail.Img src="cid:logo" alt="Acme" width={120} height={32} />;
 * ```
 */
export function Img({ src, alt, width, height }: {
  src: string;
  alt: string;
  width?: i32;
  height?: i32;
}): Element {
  const [wide, high] = [width, height].map((size) => (size === undefined ? undefined : `${size}`));
  const look = style([
    ["display", "block"],
    ["border", NO_SPACE],
    ["max-width", "100%"],
    ["height", high === undefined ? "auto" : `${high}px`],
  ]);
  const sizes = attribute("width", wide) + attribute("height", high);
  const start = `<img${attribute("src", safeUrl(src, true))}${attribute("alt", alt)}`;
  return new Html((to) => to.raw(`${start}${sizes}${look}>`));
}

/**
 * A line between two parts.
 * @example
 * ```ts
 * const line = <mail.Hr color="#d1d5db" />;
 * ```
 */
export function Hr({ color = LINE }: { color?: string }): Element {
  const known = checked("color", color) === "" ? LINE : color;
  const look = style([
    ["margin", "24px 0"],
    ["border", NO_SPACE],
    ["border-top", `1px solid ${known}`],
  ]);
  return new Html((to) => to.raw(`<hr${look}>`));
}

/**
 * What the list of messages shows after the subject. The message itself does not show it.
 * @example
 * ```ts
 * const start = <mail.Preview>Your order is on its way</mail.Preview>;
 * ```
 */
export function Preview({ children }: { children: string }): Element {
  const look = style([
    ["display", "none"],
    ["max-height", NO_SPACE],
    ["max-width", NO_SPACE],
    ["overflow", "hidden"],
    ["opacity", NO_SPACE],
    ["font-size", "1px"],
    ["line-height", "1px"],
    ["mso-hide", "all"],
  ]);
  return around(`<div${look}>`, children, `${FILLER.repeat(FILLER_COUNT)}</div>`);
}
