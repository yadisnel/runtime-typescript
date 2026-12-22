import { sql } from "rt:sql";

interface User {
  id: number;
  name: string;
}

export async function user(id: number): Promise<User | undefined> {
  return await sql<User>`select id, name from users where id = ${id}`.maybeOne();
}
