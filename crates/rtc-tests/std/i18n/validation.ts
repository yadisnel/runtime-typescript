import { locale } from "rt:i18n";
import { followLocale, type Min, tryValidate } from "rt:validate";

// The messages of the validation are in the locale of the project once a program has `rt:i18n` (049 FR-007).

function shown(): string {
  const result = tryValidate<{ age: i32 & Min<18> }>(JSON.parse('{"age":12}'));
  return result.ok ? "ok" : result.error.message;
}

export function run(): string {
  const before = shown();
  followLocale(() => "es");
  const spanish = shown();
  followLocale(() => locale());
  return `${locale()} ${before === shown()} ${before !== spanish}`;
}
