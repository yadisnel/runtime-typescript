import { sql } from "rt:sql";

export async function adults(): Promise<{ name: string }[]> {
  return await sql<{ name: string }>`select name from users where age > ${17}`;
}
