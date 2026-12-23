// The exports of `rt:text` as its contracts declare them, for the programs of the suites until `std/text` exists.

export declare function format(template: string, ...args: Formattable[]): string;

export declare function formatTo(out: StringBuilder, template: string, ...args: Formattable[]): void;

export declare function re<Groups>(strings: TemplateStringsArray, ...subs: never[]): Regex<Groups>;

export declare function graphemes(s: string): IteratorObject<string>;

export declare function graphemeCount(s: string): i64;

export declare function codePoints(s: string): IteratorObject<i32>;

export declare function words(s: string, locale?: string): IteratorObject<string>;

export declare function displayWidth(s: string): i64;

export declare function normalize(s: string, form: "NFC" | "NFD" | "NFKC" | "NFKD"): string;

export declare function isNormalized(s: string, form: "NFC" | "NFD" | "NFKC" | "NFKD"): boolean;

export declare function caseFold(s: string): string;

export declare function equalsIgnoreCase(a: string, b: string): boolean;

export declare function slugify(s: string, options?: { separator?: string; lower?: boolean; maxLength?: i64; locale?: string }): string;

export declare function camelCase(s: string): string;

export declare function pascalCase(s: string): string;

export declare function snakeCase(s: string): string;

export declare function kebabCase(s: string): string;

export declare function titleCase(s: string, locale?: string): string;

export declare function shorten(s: string, maxGraphemes: i64, ellipsis?: string): string;

export declare function wrap(s: string, width: i64, options?: { indent?: string; breakWords?: boolean }): string;

export declare function dedent(s: string): string;

export declare function indent(s: string, prefix: string): string;

export declare function escapeHtml(s: string): string;

export declare function unescapeHtml(s: string): string;

export declare function levenshtein(a: string, b: string): i64;

export declare function similarity(a: string, b: string): f64;

export declare class StringBuilder {
  constructor(capacity?: i64);
  append(s: string | Formattable): this;
  appendLine(s?: string): this;
  appendChar(codePoint: i32): this;
  readonly length: i64;
  readonly byteLength: i64;
  clear(): void;
  toString(): string;
}

export declare class Regex<Groups> {
  private constructor();
  static compile(pattern: string, flags?: string): Regex<Record<never, never>>;
  test(s: string): boolean;
  find(s: string, from?: i64): RegexMatch<Groups> | null;
  findAll(s: string): IteratorObject<RegexMatch<Groups>>;
  captures(s: string): Groups | null;
  replace(s: string, by: string | ((m: RegexMatch<Groups>) => string)): string;
  replaceAll(s: string, by: string | ((m: RegexMatch<Groups>) => string)): string;
  split(s: string, limit?: i64): string[];
  readonly source: string;
  readonly flags: string;
}

export declare class Template<Vars extends object> {
  private constructor();
  static compile<Vars extends object>(source: string): Template<Vars>;
  render(vars: Vars): string;
  renderTo(out: StringBuilder, vars: Vars): void;
}

// What the contracts name and do not declare.

export type Formattable = string | number | i64 | u64 | bigint | boolean | null | undefined | object;
export interface RegexMatch<G> { readonly text: string; readonly index: i64; readonly groups: G }
