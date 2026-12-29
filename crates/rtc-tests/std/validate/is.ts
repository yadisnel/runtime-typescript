import { is, type MinLength, type Trim, validator } from "rt:validate";

// `is` narrows a value that the program knows nothing of, and `validator` gives the validator of a type (048 FR-007).

interface User {
  name: string & MinLength<1>;
  age: i32;
}

function shown(value: unknown): string {
  if (is<User>(value)) {
    return `${value.name} ${value.age + 1}`;
  }
  if (is<string[]>(value)) {
    return value.join("+");
  }
  if (is<[string, i32]>(value)) {
    return `${value[0]} at ${value[1]}`;
  }
  if (is<string & Trim>(value)) {
    return `[${value}]`;
  }
  return is<i32>(value) ? `${value}` : "other";
}

export function run(): string {
  const made: User = { name: "m", age: 1 };
  const values: unknown[] = [made, JSON.parse('{"name":"j","age":2}'), JSON.parse('{"name":"","age":2}')];
  values.push(JSON.parse('["a","b"]'), ["c"], JSON.parse('["p",4]'), "  t ", 7, 7.5, null);
  const lines = values.map(shown);
  const users = validator<User>();
  lines.push(users.validate(JSON.parse('{"name":"v","age":3}')).name);
  const result = users.tryValidate(3);
  lines.push(result.ok ? "ok" : `${result.error.issues.length}`);
  return lines.join("\n");
}
