// The books of the catalogue, which are in the database.
import { postgres } from "rt:postgres";
import { sql, useDatabase } from "rt:sql";
import type { Max, MaxLength, Min, MinLength } from "rt:validate";

import { settings } from "./config.ts";

useDatabase(postgres.connect(settings().database));

/** What a client says of a book. */
export interface Draft {
  readonly title: string & MinLength<1> & MaxLength<200>;
  readonly author: string & MinLength<1> & MaxLength<100>;
  readonly year: i32 & Min<1450> & Max<2100>;
}

/** A book of the catalogue. */
interface Book {
  readonly id: i32;
  readonly title: string;
  readonly author: string;
  readonly year: i32;
}

/** What a list of books may ask for. */
export interface Filter {
  readonly author?: string;
  /** The first year. */
  readonly from?: i32;
}

/** The books that a filter lets through. */
export async function search({ author, from }: Filter): Promise<readonly Book[]> {
  return await sql<Book>`
    select id, title, author, year from books
    where author = coalesce(cast(${author ?? null} as text), author)
      and year >= coalesce(cast(${from ?? null} as integer), year)
    order by id
  `;
}

export async function find(id: i32): Promise<Book | undefined> {
  return await sql<Book>`select id, title, author, year from books where id = ${id}`.maybeOne();
}

/** Writes a book in its number. It says whether the number was free. */
export async function put(id: i32, { title, author, year }: Draft): Promise<boolean> {
  const added = await sql`
    insert into books (id, title, author, year) values (${id}, ${title}, ${author}, ${year})
    on conflict (id) do nothing
  `.exec();
  if (added.rowsAffected > 0) {
    return true;
  }
  await sql`update books set title = ${title}, author = ${author}, year = ${year} where id = ${id}`.exec();
  return false;
}

/** Takes a book away. It says whether there was one. */
export async function remove(id: i32): Promise<boolean> {
  const { rowsAffected } = await sql`delete from books where id = ${id}`.exec();
  return rowsAffected > 0;
}
