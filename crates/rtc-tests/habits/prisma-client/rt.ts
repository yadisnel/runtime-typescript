import { sql } from "rt:sql";

interface User {
  id: number;
  name: string;
}

export async function users(): Promise<User[]> {
  return await sql<User>`select id, name from users where active`;
}
