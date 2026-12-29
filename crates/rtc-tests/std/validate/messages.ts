import { followLocale, type Max, type MaxLength, messages, type Min, tryValidate } from "rt:validate";

// The messages in the language of the locale, and those that a program changes (048 FR-005).

interface Form {
  name: string & MaxLength<3>;
  age: i32 & Min<18> & Max<99>;
  kind: "a" | "b";
}

const WRONG = '{"name":"abcd","age":12}';

function shown(): string {
  const result = tryValidate<Form>(JSON.parse(WRONG));
  return result.ok ? "ok" : result.error.message;
}

export function run(): string {
  const lines = [shown()];
  let locale = "es";
  followLocale(() => locale);
  lines.push(shown());
  locale = "es-MX";
  messages("es-MX", { required: "Falta {expected}, llegó {received}" });
  lines.push(shown());
  locale = "fr-CA";
  messages("fr", { min: "Au moins {expected}" });
  lines.push(shown());
  locale = "ES";
  messages("es", { min: "Mínimo {expected}" });
  lines.push(shown());
  return lines.join("\n--\n");
}
