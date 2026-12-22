import { type Email, type MinLength, validate } from "rt:validate";

interface User {
  name: string & MinLength<1>;
  email: Email;
}

export function read(value: unknown): string {
  return validate<User>(value).name;
}
