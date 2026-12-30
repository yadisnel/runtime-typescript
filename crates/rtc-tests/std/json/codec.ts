// The options of a codec (026 FR-006).
import { json } from "rt:json";
import { ValidationError } from "rt:validate";

const lines: string[] = [];

function print(...values: unknown[]): void {
  lines.push(values.map((value) => String(value)).join(" "));
}

interface User {
  id: i32;
  firstName: string;
  homeURLPath: string;
  _isActive: boolean;
  secret?: string;
}

const user: User = { id: 1, firstName: "Ana", homeURLPath: "/a", _isActive: true, secret: "x" };
for (const style of ["camel", "snake", "kebab", "pascal"] as const) {
  const codec = json.codec<User>({ case: style });
  const text = codec.stringify(user);
  print(text, codec.parse(text).homeURLPath);
}

const codec = json.codec<User>({
  case: "snake",
  rename: { id: "user/id" },
  skip: ["secret"],
  defaults: { firstName: "nobody", _isActive: false },
  unknownFields: "error",
});
print(codec.stringify(user));
const read = codec.parse('{"user/id": 7, "home_url_path": "/"}');
print(read.id, read.firstName, read._isActive, read.secret);
print(codec.parse('{"user/id": 7, "home_url_path": "/", "first_name": "Eva"}').firstName);
const wrong = codec.tryParse('{"id": 7, "home_url_path": 1, "other": {"a": []}}');
if (wrong.isErr() && wrong.error instanceof ValidationError) {
  print(wrong.error.issues.map(({ path, code }) => `${path} ${code}`).join(", "));
}
const broken = codec.tryParse('{\n"id": }');
print(broken.isErr() ? broken.error.message : "read");
try {
  json.codec<User>({ rename: { id: "firstName" } });
} catch (error) {
  print(error instanceof TypeError ? `${error.code} ${error.message}` : "another");
}

export function run(): string {
  return lines.join("\n");
}
