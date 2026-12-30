import { en } from "./validation_en.ts";
import { es } from "./validation_es.ts";

/** What an issue is. */
export type IssueCode =
  | "required"
  | "type"
  | "enum"
  | "integer"
  | "min"
  | "max"
  | "minLength"
  | "maxLength"
  | "pattern"
  | "format"
  | "unknownField"
  | "depth"
  | "custom";

/** What the type asked for and the kind of the value. */
export interface ValidationParams {
  readonly expected: string;
  readonly received: string;
}

export type Messages = Partial<Record<IssueCode, string>>;

const ENGLISH = "en";

/** The messages of each locale, by its tag in lower case. */
const tables = new Map<string, Messages>([[ENGLISH, en], ["es", es]]);

let activeLocale: () => string = () => ENGLISH;

/**
 * Changes the messages of the validation errors in a language.
 * @example
 * ```ts
 * messages("es", { required: "Falta este dato." });
 * ```
 */
export function messages(locale: string, table: Partial<Record<IssueCode, string>>): void {
  const tag = locale.toLowerCase();
  tables.set(tag, { ...tables.get(tag), ...table });
}

/**
 * Sets the function that says the locale of the messages, which is asked for each one. `rt:i18n` calls it when a program
 * uses it.
 * @example
 * ```ts
 * followLocale(() => "es");
 * ```
 */
export function followLocale(active: () => string): void {
  activeLocale = active;
}

/** The locale of the messages of an error. */
export function currentLocale(): string {
  return activeLocale().toLowerCase();
}

/** The template of `code` in the locale `tag`, or in the nearest one that has it: `es-ar`, `es` and then `en`. */
function templateOf(code: IssueCode, tag: string): string {
  const found = tables.get(tag)?.[code];
  if (found !== undefined) {
    return found;
  }
  const end = tag.lastIndexOf("-");
  if (end > 0) {
    return templateOf(code, tag.slice(0, end));
  }
  return tag === ENGLISH ? code : templateOf(code, ENGLISH);
}

/** The message of an issue in the locale `tag`. */
export function messageOf(code: IssueCode, params: ValidationParams, tag: string): string {
  // The kind of the value goes first: what was expected may have any text.
  const text = templateOf(code, tag).split("{received}").join(params.received);
  return text.split("{expected}").join(params.expected);
}
