// `URLPattern` (021 FR-004). The runtime reads the pattern into the regular expression of each part of a URL.
import { elementAt } from "../lang/native.ts";
import { named } from "../lang/regexp.ts";
import { urlPattern, urlPatternInput } from "./native.ts";
import type { URL } from "./url.ts";

/** The parts of a `URLPattern`, each one a pattern. */
export interface URLPatternInit {
  baseURL?: string;
  hash?: string;
  hostname?: string;
  password?: string;
  pathname?: string;
  port?: string;
  protocol?: string;
  search?: string;
  username?: string;
}

/** What a `URLPattern` is made of and compared with. */
export type URLPatternInput = string | URLPatternInit;

/** Whether a `URLPattern` takes upper and lower case as the same. */
export interface URLPatternOptions {
  ignoreCase?: boolean;
}

/** The text of each group, nothing for one that took no part. */
export type PatternGroups = Partial<NonNullable<RegExpExecArray["groups"]>>;

/** What a part of an address has for each group of its pattern. */
export interface URLPatternComponentResult {
  input: string;
  groups: PatternGroups;
}

/** What `exec` finds in each part of an address. */
export interface URLPatternResult {
  hash: URLPatternComponentResult;
  hostname: URLPatternComponentResult;
  inputs: URLPatternInput[];
  password: URLPatternComponentResult;
  pathname: URLPatternComponentResult;
  port: URLPatternComponentResult;
  protocol: URLPatternComponentResult;
  search: URLPatternComponentResult;
  username: URLPatternComponentResult;
}

/** The parts, by their place in what the runtime gives. */
const PROTOCOL = 0;
const USERNAME = 1;
const PASSWORD = 2;
const HOSTNAME = 3;
const PORT = 4;
const PATHNAME = 5;
const SEARCH = 6;
const HASH = 7;
const PARTS = 8;

/** What the runtime gives of each part of a pattern. */
const FIELDS = 4;

function invalid(message: string): TypeError {
  const error = new TypeError(message);
  error.code = "ERR_INVALID_URL_PATTERN";
  return error;
}

/** What the runtime takes: the name of each part and its text. */
function given(input: URLPatternInput, base: string | URL | undefined): string[] {
  const list: string[] = [];
  const add = (name: string, text: string | undefined): void => {
    if (text !== undefined) {
      list.push(name, text);
    }
  };
  if (typeof input === "string") {
    add("text", input);
    add("base", typeof base === "object" ? base.href : base);
    return list;
  }
  if (base !== undefined) {
    throw invalid("The parts of a URL have their base URL in 'baseURL'");
  }
  add("base", input.baseURL);
  add("protocol", input.protocol);
  add("username", input.username);
  add("password", input.password);
  add("hostname", input.hostname);
  add("port", input.port);
  add("pathname", input.pathname);
  add("search", input.search);
  add("hash", input.hash);
  return list;
}

/** What a pattern says of a part of a URL. */
class Part {
  readonly #regex: RegExp;
  readonly #names: readonly string[];

  constructor(readonly pattern: string, regex: string, flags: string, names: string) {
    this.#regex = new RegExp(regex, flags);
    this.#names = names === "" ? [] : names.split(" ");
  }

  test(text: string): boolean {
    return this.#regex.test(text);
  }

  exec(text: string): URLPatternComponentResult | null {
    const found = this.#regex.exec(text);
    if (found === null) {
      return null;
    }
    const groups = named<string, PatternGroups>(this.#names, found);
    return { input: text, groups: groups ?? {} };
  }
}

/**
 * Tells whether an address has a form, and takes its parts.
 * @example
 * ```ts
 * const users = new URLPattern({ pathname: "/users/:id" });
 * const found = users.exec("https://example.com/users/7");
 * console.log(found?.pathname.groups["id"]); // 7
 * ```
 */
export class URLPattern {
  readonly #parts: Part[] = [];
  readonly hasRegExpGroups: boolean;

  constructor(
    input: URLPatternInput = {},
    baseOrOptions?: string | URL | URLPatternOptions,
    options?: URLPatternOptions,
  ) {
    const isBase =
      typeof baseOrOptions === "string" || (baseOrOptions !== undefined && "href" in baseOrOptions);
    const base = isBase ? baseOrOptions : undefined;
    const chosen = isBase || baseOrOptions === undefined ? options : baseOrOptions;
    const texts = urlPattern(given(input, base));
    if (texts.length === 1) {
      throw invalid(elementAt(texts, 0));
    }
    let hasGroups = false;
    for (let part = 0; part < PARTS; part += 1) {
      const at = part * FIELDS;
      const flags = chosen?.ignoreCase === true && part >= PATHNAME ? "vi" : "v";
      this.#parts.push(
        new Part(elementAt(texts, at), elementAt(texts, at + 1), flags, elementAt(texts, at + 2)),
      );
      hasGroups ||= elementAt(texts, at + 3) !== "";
    }
    this.hasRegExpGroups = hasGroups;
  }

  get [Symbol.toStringTag](): string {
    return "URLPattern";
  }

  get protocol(): string {
    return this.#pattern(PROTOCOL);
  }

  get username(): string {
    return this.#pattern(USERNAME);
  }

  get password(): string {
    return this.#pattern(PASSWORD);
  }

  get hostname(): string {
    return this.#pattern(HOSTNAME);
  }

  get port(): string {
    return this.#pattern(PORT);
  }

  get pathname(): string {
    return this.#pattern(PATHNAME);
  }

  get search(): string {
    return this.#pattern(SEARCH);
  }

  get hash(): string {
    return this.#pattern(HASH);
  }

  test(input: URLPatternInput = {}, baseURL?: string | URL): boolean {
    const texts = urlPatternInput(given(input, baseURL));
    return texts.length > 0 && this.#parts.every((part, at) => part.test(elementAt(texts, at)));
  }

  exec(input: URLPatternInput = {}, baseURL?: string | URL): URLPatternResult | null {
    const texts = urlPatternInput(given(input, baseURL));
    if (texts.length === 0) {
      return null;
    }
    const found: URLPatternComponentResult[] = [];
    for (const [at, part] of this.#parts.entries()) {
      const result = part.exec(elementAt(texts, at));
      if (result === null) {
        return null;
      }
      found.push(result);
    }
    const inputs: URLPatternInput[] = [input];
    if (baseURL !== undefined) {
      inputs.push(typeof baseURL === "string" ? baseURL : baseURL.href);
    }
    return {
      inputs,
      protocol: elementAt(found, PROTOCOL),
      username: elementAt(found, USERNAME),
      password: elementAt(found, PASSWORD),
      hostname: elementAt(found, HOSTNAME),
      port: elementAt(found, PORT),
      pathname: elementAt(found, PATHNAME),
      search: elementAt(found, SEARCH),
      hash: elementAt(found, HASH),
    };
  }

  #pattern(part: number): string {
    return elementAt(this.#parts, part).pattern;
  }
}
