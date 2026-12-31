// Who may sign in, and who the session of a request belongs to.
import { auth, password, session } from "rt:auth";
import { sql } from "rt:sql";

import "./database.ts";

interface Person {
  id: string;
  email: string;
  name: string;
}

interface Known extends Person {
  password: string;
}

export const sessions = session<{ userId: string }>();

export const who = auth<Person>({
  session: sessions,
  load: async (id) =>
    await sql<Person>`select id, email, name from people where id = ${id}`.maybeOne() ?? null,
});

/** Somebody new, or null when the address has an account. */
export async function add(name: string, email: string, secret: string): Promise<Person | null> {
  const person: Person = { id: crypto.randomUUID(), email: email.toLowerCase(), name };
  const hash = await password.hash(secret);
  const { rowsAffected } = await sql`
    insert into people (id, email, name, password)
    values (${person.id}, ${person.email}, ${person.name}, ${hash})
    on conflict (email) do nothing
  `.exec();
  return rowsAffected === 0 ? null : person;
}

/** A hash that no password has, so that an address without an account takes as long as a wrong password. */
const nobody = password.hash(crypto.randomUUID());

/** Who has this address and this password. */
export async function find(email: string, secret: string): Promise<Person | null> {
  const known = await sql<Known>`
    select id, email, name, password from people where email = ${email.toLowerCase()}
  `.maybeOne();
  const isRight = await password.verify(secret, known?.password ?? await nobody);
  return known !== undefined && isRight
    ? { id: known.id, email: known.email, name: known.name }
    : null;
}
