import {
  type Email,
  type Integer,
  type Iso8601,
  type Max,
  type MaxLength,
  type Min,
  type MinLength,
  type Pattern,
  type Trim,
  tryValidate,
  type Url,
  type Uuid,
  validate,
} from "rt:validate";

// Every refinement at its limit and past it (048 FR-003).

interface Signup {
  email: Email;
  age: i32 & Min<18>;
}

function issues<T>(value: unknown): string {
  const result = tryValidate<T>(value);
  return result.ok ? "ok" : result.error.issues.map((i) => `${i.path}: ${i.code} ${i.params.expected}`).join(", ");
}

export function run(): string {
  const lines = [issues<Signup>(JSON.parse('{ "email": "x", "age": 12 }'))];
  const range: unknown[] = [0, 1.5, 150, -1, 151];
  lines.push(range.map((n) => issues<number & Min<0> & Max<150>>(n)).join(" | "));
  const whole: unknown[] = [1, -1e300, 0.5, "1"];
  lines.push(whole.map((n) => issues<number & Integer>(n)).join(" | "));
  const texts: unknown[] = ["a", "ñé", "👨‍👩‍👧x", "", "abc"];
  lines.push(texts.map((s) => issues<string & MinLength<1> & MaxLength<2>>(s)).join(" | "));
  const lists: unknown[] = [[], ["a"], ["a", "b"], [1]];
  lines.push(lists.map((l) => issues<string[] & MinLength<1> & MaxLength<1>>(l)).join(" | "));
  const plates: unknown[] = ["1234-BCD", "x1234-BCD", "ñ"];
  lines.push(plates.map((s) => issues<string & Pattern<"^\\d{4}-[A-Z]{3}$">>(s)).join(" | "));
  const formats: unknown[] = ["a@b.org", "https://a.org/x", "019b1c2d-3e4f-7abc-8def-0123456789ab", "2026-12-23T10:00:00Z"];
  lines.push(formats.map((s) => issues<Email>(s)).join(" | "));
  lines.push(formats.map((s) => issues<Url>(s)).join(" | "));
  lines.push(formats.map((s) => issues<Uuid>(s)).join(" | "));
  lines.push(formats.map((s) => issues<Iso8601>(s)).join(" | "));
  lines.push(`[${validate<string & Trim & MinLength<1>>("  a b \n")}] ${issues<string & Trim & MinLength<1>>("  ")}`);
  const list = validate<(string & Trim)[]>([" a", "b "]);
  lines.push(`[${list.join("")}]`);
  lines.push(issues<(string & MinLength<2>) | null>(null), issues<(string & MinLength<2>) | null>("a"));
  const plain: string & MinLength<3> = "a";
  lines.push(plain);
  return lines.join("\n");
}
