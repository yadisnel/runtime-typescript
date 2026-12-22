import { validate } from "rt:validate";

interface User {
  name: string;
}

export async function user(id: string): Promise<string> {
  const response = await fetch(`https://example.com/users/${id}`);
  const data = validate<User>(await response.json());
  return data.name;
}
