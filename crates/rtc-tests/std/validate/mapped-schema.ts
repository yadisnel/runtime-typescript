import { jsonSchema, tryValidate } from "rt:validate";

// The schema and the issues of a mapped type follow the order of its keys (048 FR-006, JD-011).

type Sizes = Record<"width" | "height" | "depth", number>;

export function run(): string {
  const checked = tryValidate<Sizes>(JSON.parse('{"depth":"d","height":"h","width":"w"}'));
  const issues = checked.ok ? [] : checked.error.issues.map((issue) => issue.path);
  return `${JSON.stringify(jsonSchema<Sizes>())}\n${issues.join()}`;
}
