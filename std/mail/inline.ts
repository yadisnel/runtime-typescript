// The styles of a message in its elements (050 FR-004): many clients leave out the `style` elements of the HTML.

import { escapedValue } from "../ui/escape.ts";
import {
  type Declaration,
  declarationsOf,
  matches,
  type Node,
  type Rule,
  type Sheet,
  sheetOf,
} from "./css.ts";
import { CloseTag, OpenTag, TextToken, type Token, tokensOf } from "./tokens.ts";

const STYLE = "style";
/** What ends a tag. */
const END = /\s*\/?>$/;

/** Whether a tag starts a style sheet for every screen. One for the printer stays where it is. */
function isSheet({ name, attributes }: OpenTag): boolean {
  const media = (attributes.get("media") ?? "").trim().toLowerCase();
  return name === STYLE && (media === "" || media === "all");
}

/** The style sheets of the HTML, as one. */
function sheetIn(tokens: readonly Token[]): Sheet {
  const parts: string[] = [];
  let isStyle = false;
  for (const token of tokens) {
    if (isStyle && token instanceof TextToken) {
      parts.push(token.source);
    }
    isStyle = token instanceof OpenTag && isSheet(token);
  }
  return sheetOf(parts.join("\n"));
}

/** The declarations of `node`, from the one that weighs least to the one that weighs most. */
function ordered(node: Node, rules: readonly Rule[]): Declaration[] {
  // The order of the sheet stays between two with one specificity.
  const found = rules
    .filter(({ selector }) => matches(node, selector))
    .toSorted((a, b) => a.selector.specificity - b.selector.specificity);
  const ofSheet = found.flatMap(({ declarations }) => [...declarations]);
  const own = declarationsOf(node.attributes.get(STYLE) ?? "");
  const isImportant = (one: Declaration): boolean => one.isImportant;
  const isUsual = (one: Declaration): boolean => !one.isImportant;
  return [
    ...ofSheet.filter(isUsual),
    ...own.filter(isUsual),
    ...ofSheet.filter(isImportant),
    ...own.filter(isImportant),
  ];
}

/** The `style` attribute of `node`. A property has its last value, in the place of the last one. */
function styleOf(node: Node, rules: readonly Rule[]): string {
  const values = new Map<string, string>();
  for (const { name, value } of ordered(node, rules)) {
    values.delete(name);
    values.set(name, value);
  }
  return [...values].map(([name, value]) => `${name}:${value};`).join("");
}

function withStyle(tag: OpenTag, style: string): string {
  if (style === "") {
    return tag.source;
  }
  const { unstyled } = tag;
  const end = END.exec(unstyled)?.[0] ?? "";
  return `${unstyled.slice(0, unstyled.length - end.length)} style="${escapedValue(style)}"${end}`;
}

/** The elements that are open while the HTML is read. */
class Tree {
  #open: Node | null = null;
  /** The last element inside each open one, and that of the document. */
  readonly #last = new Map<Node | null, Node>();

  add(tag: OpenTag): Node {
    const { name, attributes } = tag;
    const parent = this.#open;
    const classes = (attributes.get("class") ?? "").split(/\s+/).filter((one) => one !== "");
    const node: Node = {
      name,
      attributes,
      classes,
      parent,
      previous: this.#last.get(parent) ?? null,
    };
    this.#last.set(parent, node);
    if (!tag.isEmpty) {
      this.#open = node;
    }
    return node;
  }

  /** Closes the nearest open element with the name, and those inside it. */
  close(name: string): void {
    let node = this.#open;
    while (node !== null && node.name !== name) {
      node = node.parent;
    }
    if (node !== null) {
      this.#open = node.parent;
    }
  }
}

/** `html` with the rules of its `style` elements in the `style` of each element. The rest stays in one `style`. */
export function inlined(html: string): string {
  const tokens = tokensOf(html);
  const { rules, rest } = sheetIn(tokens);
  if (rules.length === 0) {
    return html;
  }
  const tree = new Tree();
  const parts: string[] = [];
  let kept = rest === "" ? "" : `<style>${rest}</style>`;
  let isStyle = false;
  for (const token of tokens) {
    if (token instanceof OpenTag) {
      const node = tree.add(token);
      isStyle = isSheet(token);
      if (!isStyle) {
        parts.push(withStyle(token, styleOf(node, rules)));
      }
    } else if (isStyle) {
      // The end of the element, or its text.
      if (token instanceof CloseTag) {
        tree.close(token.name);
        parts.push(kept);
        kept = "";
        isStyle = false;
      }
    } else {
      if (token instanceof CloseTag) {
        tree.close(token.name);
      }
      parts.push(token.source);
    }
  }
  return parts.join("");
}
