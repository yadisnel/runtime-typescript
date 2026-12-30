// The rules of a style sheet for the elements of a message (050 FR-004). A program that sends mail reads its `style` elements
// here: the style sheets of a project go through `rtc-css` when it is built (045).

/** A property with its value. */
export interface Declaration {
  readonly name: string;
  readonly value: string;
  readonly isImportant: boolean;
}

/** An element of the HTML, with those around it that a selector may name. */
export interface Node {
  readonly name: string;
  readonly attributes: ReadonlyMap<string, string>;
  readonly classes: readonly string[];
  readonly parent: Node | null;
  /** The element before it, inside the same one. */
  readonly previous: Node | null;
}

type Combinator = " " | ">" | "+" | "~";

interface AttributeTest {
  readonly name: string;
  /** None when the element only has to have the attribute. */
  readonly value: string | undefined;
}

/** What a selector asks of one element. */
interface Compound {
  /** Empty for any name. */
  name: string;
  id: string;
  readonly classes: string[];
  readonly attributes: AttributeTest[];
}

/** The last element of a selector, with what each one before it is to the next. */
interface Selector {
  readonly compound: Compound;
  readonly before: { readonly combinator: Combinator; readonly selector: Selector } | null;
  readonly specificity: number;
}

/** A selector with its declarations. */
export interface Rule {
  readonly selector: Selector;
  readonly declarations: readonly Declaration[];
}

/** What a style sheet has. */
export interface Sheet {
  readonly rules: readonly Rule[];
  /** What no `style` attribute can say, such as `@media` and `a:hover`. */
  readonly rest: string;
}

const COMMENT = /\/\*[\s\S]*?(?:\*\/|$)/g;
const IMPORTANT = /\s*!\s*important\s*$/i;
const OPENING = "([{";
const CLOSING = ")]}";
/** The parts of a selector: a combinator, a name, a class, an id and an attribute. */
const PART =
  /(\s*[>+~]\s*|\s+)|(\*|[a-z][\w-]*)|\.([\w\u0080-\uffff-]+)|#([\w\u0080-\uffff-]+)|\[\s*([\w-]+)\s*(?:=\s*(?:"([^"]*)"|'([^']*)'|([\w-]+))\s*)?\]/gi;
/** How much an id, a class and a name weigh. */
const OF_ID = 1_000_000;
const OF_CLASS = 1_000;

/** The place of the first of `marks` from `start` on that is in no string and in no brackets, or the end. */
function placeOf(css: string, marks: string, start: number): number {
  let depth = 0;
  let quote = "";
  for (let at = start; at < css.length; at += 1) {
    const char = css.charAt(at);
    if (char === "\\") {
      at += 1;
    } else if (quote !== "") {
      quote = char === quote ? "" : quote;
    } else if (depth === 0 && marks.includes(char)) {
      return at;
    } else if (char === "\"" || char === "'") {
      quote = char;
    } else if (OPENING.includes(char)) {
      depth += 1;
    } else if (CLOSING.includes(char)) {
      depth = Math.max(0, depth - 1);
    }
  }
  return css.length;
}

/** The parts of `css` between each `mark`. */
function split(css: string, mark: string): string[] {
  const parts: string[] = [];
  for (let at = 0; at <= css.length;) {
    const end = placeOf(css, mark, at);
    parts.push(css.slice(at, end).trim());
    at = end + 1;
  }
  return parts.filter((part) => part !== "");
}

/** The declarations of a block or of a `style` attribute. */
export function declarationsOf(css: string): Declaration[] {
  const found: Declaration[] = [];
  for (const one of split(css.replace(COMMENT, ""), ";")) {
    const place = one.indexOf(":");
    const written = one.slice(0, place).trim();
    const name = written.startsWith("--") ? written : written.toLowerCase();
    const given = one.slice(place + 1).trim();
    const value = given.replace(IMPORTANT, "");
    if (place > 0 && value !== "") {
      found.push({ name, value, isImportant: value !== given });
    }
  }
  return found;
}

function noCompound(): Compound {
  return { name: "", id: "", classes: [], attributes: [] };
}

function weightOf({ name, id, classes, attributes }: Compound): number {
  const ofClasses = (classes.length + attributes.length) * OF_CLASS;
  return (id === "" ? 0 : OF_ID) + ofClasses + (name === "" ? 0 : 1);
}

function combinatorOf(written: string): Combinator {
  switch (written.trim()) {
    case ">":
      return ">";
    case "+":
      return "+";
    case "~":
      return "~";
    default:
      return " ";
  }
}

/** Adds to `compound` the part of a selector that is no combinator. */
function addPart(compound: Compound, found: RegExpExecArray): void {
  const [name, ofClass, id, attribute] = [found[2], found[3], found[4], found[5]];
  if (name !== undefined) {
    compound.name = name === "*" ? "" : name.toLowerCase();
  } else if (ofClass !== undefined) {
    compound.classes.push(ofClass);
  } else if (id !== undefined) {
    compound.id = id;
  } else if (attribute !== undefined) {
    const value = found[6] ?? found[7] ?? found[8];
    compound.attributes.push({ name: attribute.toLowerCase(), value });
  }
}

/** The selector that `text` writes, or none when it names something that the HTML does not say, as `:hover`. */
function selectorOf(text: string): Selector | null {
  let compound = noCompound();
  let before: Selector["before"] = null;
  let sum = 0;
  let end = 0;
  let isStarted = false;
  for (const found of text.matchAll(PART)) {
    if (found.index !== end) {
      return null;
    }
    end += found[0].length;
    const combinator = found[1];
    if (combinator === undefined) {
      addPart(compound, found);
      isStarted = true;
      continue;
    }
    if (!isStarted) {
      return null;
    }
    sum += weightOf(compound);
    before = {
      combinator: combinatorOf(combinator),
      selector: { compound, before, specificity: sum },
    };
    compound = noCompound();
    isStarted = false;
  }
  return end === text.length && isStarted
    ? { compound, before, specificity: sum + weightOf(compound) }
    : null;
}

/** The rules of a style sheet, and what is not one of them. */
export function sheetOf(source: string): Sheet {
  const css = source.replace(COMMENT, "");
  const rules: Rule[] = [];
  const rest: string[] = [];
  for (let at = 0; at < css.length;) {
    const place = placeOf(css, "{;", at);
    const head = css.slice(at, place).trim();
    if (css.charAt(place) !== "{") {
      // A statement as `@import`, or the end.
      if (head.startsWith("@")) {
        rest.push(`${head};`);
      }
      at = place + 1;
      continue;
    }
    const end = placeOf(css, "}", place + 1);
    const block = css.slice(place + 1, end).trim();
    at = end + 1;
    // A rule with others inside is for the client too.
    if (head.startsWith("@") || block.includes("{")) {
      rest.push(`${head}{${block}}`);
      continue;
    }
    const declarations = declarationsOf(block);
    for (const one of split(head, ",")) {
      const selector = selectorOf(one);
      if (selector === null) {
        rest.push(`${one}{${block}}`);
      } else {
        rules.push({ selector, declarations });
      }
    }
  }
  return { rules, rest: rest.join("") };
}

function isLike(node: Node, { name, id, classes, attributes }: Compound): boolean {
  return (
    (name === "" || node.name === name) &&
    (id === "" || node.attributes.get("id") === id) &&
    classes.every((one) => node.classes.includes(one)) &&
    attributes.every(({ name: key, value }) =>
      value === undefined ? node.attributes.has(key) : node.attributes.get(key) === value)
  );
}

/** Whether `selector` names `node`. */
export function matches(node: Node, { compound, before }: Selector): boolean {
  if (!isLike(node, compound)) {
    return false;
  }
  if (before === null) {
    return true;
  }
  const { combinator, selector } = before;
  const isInside = combinator === " " || combinator === ">";
  const isNear = combinator === ">" || combinator === "+";
  let other = isInside ? node.parent : node.previous;
  while (other !== null) {
    if (matches(other, selector)) {
      return true;
    }
    if (isNear) {
      return false;
    }
    other = isInside ? other.parent : other.previous;
  }
  return false;
}
