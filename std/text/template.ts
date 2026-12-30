import { type Formattable, StringBuilder, textOf } from "./builder.ts";
import { keysOf, textTitle, shownOf } from "./native.ts";

/** The value that a tag names, and those of the blocks around it. */
class Scope {
  constructor(private readonly value: Formattable, private readonly outer: Scope | undefined) {}

  /** The value of `path`, whose first name is of the nearest block that has it; `this` is the value of the block. */
  find(path: readonly string[]): Formattable {
    const first = path[0] ?? THIS;
    let value = first === THIS ? this.value : this.named(first);
    for (const name of path.slice(1)) {
      value = fieldOf(value, name);
    }
    return value;
  }

  private named(name: string): Formattable {
    return hasField(this.value, name) || this.outer === undefined
      ? fieldOf(this.value, name)
      : this.outer.named(name);
  }
}

const THIS = "this";
const OPEN = "{{";
const CLOSE = "}}";
const EACH = "each";
const IF = "if";
const ELSE = "else";

type Filter = (text: string) => string;

const FILTERS: readonly [string, Filter][] = [
  ["lower", (text) => text.toLowerCase()],
  ["title", (text) => textTitle(text, "")],
  ["trim", (text) => text.trim()],
  ["upper", (text) => text.toUpperCase()],
];

/** A part of a template. */
interface Part {
  writeTo(out: StringBuilder, scope: Scope): void;
}

function templateError(message: string): SyntaxError {
  const error = new SyntaxError(message);
  error.code = "ERR_TEMPLATE";
  return error;
}

function hasField(value: Formattable, name: string): boolean {
  return typeof value === "object" && value !== null && keysOf(value).includes(name);
}

/** The field `name` of a value; undefined when it has none. */
function fieldOf(value: Formattable, name: string): Formattable {
  if (typeof value !== "object" || value === null) {
    return undefined;
  }
  const place = keysOf(value).indexOf(name);
  return place < 0 ? undefined : shownOf<object, Formattable>(value)[place];
}

class Text implements Part {
  constructor(private readonly text: string) {}

  writeTo(out: StringBuilder): void {
    out.append(this.text);
  }
}

class Value implements Part {
  constructor(
    private readonly path: readonly string[],
    private readonly filters: readonly Filter[],
  ) {}

  writeTo(out: StringBuilder, scope: Scope): void {
    const value = scope.find(this.path);
    if (value === null || value === undefined) {
      return;
    }
    let text = textOf(value);
    for (const filter of this.filters) {
      text = filter(text);
    }
    out.append(text);
  }
}

class Block implements Part {
  readonly parts: Part[] = [];
  readonly otherwise: Part[] = [];
  hasElse = false;

  constructor(readonly name: string, private readonly path: readonly string[]) {}

  add(part: Part): void {
    if (this.hasElse) {
      this.otherwise.push(part);
    } else {
      this.parts.push(part);
    }
  }

  writeTo(out: StringBuilder, scope: Scope): void {
    const value = scope.find(this.path);
    if (this.name === IF) {
      writeAll(value ? this.parts : this.otherwise, out, scope);
      return;
    }
    const items: Formattable[] = Array.isArray(value) ? shownOf<object, Formattable>(value) : [];
    for (const item of items) {
      writeAll(this.parts, out, new Scope(item, scope));
    }
    if (items.length === 0) {
      writeAll(this.otherwise, out, scope);
    }
  }
}

function writeAll(parts: readonly Part[], out: StringBuilder, scope: Scope): void {
  for (const part of parts) {
    part.writeTo(out, scope);
  }
}

function pathOf(text: string): string[] {
  const path = text.trim().split(".");
  if (path.some((name) => name === "" || name.includes(" "))) {
    throw templateError(`'${text.trim()}' is not a variable of a template`);
  }
  return path;
}

function filterOf(name: string): Filter {
  for (const [known, filter] of FILTERS) {
    if (known === name) {
      return filter;
    }
  }
  throw templateError(`'${name}' is not a filter of a template`);
}

/** Reads the tags of a template; the last of `open` is the block that is being read, and the first the template. */
class Reader {
  private readonly root = new Block("", []);
  private readonly open: Block[] = [this.root];

  read(source: string): Part[] {
    let from = 0;
    for (let start = source.indexOf(OPEN); start >= 0; start = source.indexOf(OPEN, from)) {
      const end = source.indexOf(CLOSE, start);
      if (end < 0) {
        throw templateError(`the tag at ${start} has no end`);
      }
      this.add(new Text(source.slice(from, start)));
      this.tag(source.slice(start + OPEN.length, end).trim());
      from = end + CLOSE.length;
    }
    this.add(new Text(source.slice(from)));
    if (this.open.length > 1) {
      throw templateError(`the block '${this.inner().name}' has no end`);
    }
    return this.root.parts;
  }

  private inner(): Block {
    return this.open[this.open.length - 1] ?? this.root;
  }

  private add(part: Part): void {
    this.inner().add(part);
  }

  private tag(text: string): void {
    if (text.startsWith("#")) {
      this.start(text.slice(1));
    } else if (text.startsWith("/")) {
      this.end(text.slice(1).trim());
    } else if (text === ELSE) {
      this.otherwise();
    } else {
      const parts = text.split("|");
      const filters = parts.slice(1).map((name) => filterOf(name.trim()));
      this.add(new Value(pathOf(parts[0] ?? ""), filters));
    }
  }

  private start(text: string): void {
    const space = text.indexOf(" ");
    const name = space < 0 ? text : text.slice(0, space);
    if (name !== IF && name !== EACH) {
      throw templateError(`'${name}' is not a block of a template`);
    }
    const block = new Block(name, pathOf(text.slice(name.length)));
    this.add(block);
    this.open.push(block);
  }

  private end(name: string): void {
    if (this.open.length === 1 || this.inner().name !== name) {
      throw templateError(`'${name}' ends a block that is not open`);
    }
    this.open.pop();
  }

  private otherwise(): void {
    const block = this.inner();
    if (this.open.length === 1 || block.hasElse) {
      throw templateError("an 'else' without its block");
    }
    block.hasElse = true;
  }
}

/**
 * A template of text, read once.
 * @example
 * ```ts
 * const greeting = Template.compile<{ name: string }>("Hello {{name}}");
 * console.log(greeting.render({ name: "Ada" })); // Hello Ada
 * ```
 */
export class Template<Vars extends object> {
  private constructor(private readonly parts: readonly Part[]) {}

  static compile<Vars extends object>(source: string): Template<Vars> {
    return new Template<Vars>(new Reader().read(source));
  }

  render(vars: Vars): string {
    const out = new StringBuilder();
    this.renderTo(out, vars);
    return out.toString();
  }

  renderTo(out: StringBuilder, vars: Vars): void {
    writeAll(this.parts, out, new Scope(vars, undefined));
  }
}
