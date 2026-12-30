// What the page reads and does. This module never goes to the browser.
import { type Ctx, formAction, query } from "rt:http";
import { sql } from "rt:sql";
import type { MaxLength, Min, MinLength } from "rt:validate";

import "../config.ts";

export interface NewItem {
  name: string & MinLength<1> & MaxLength<100>;
  units: i32 & Min<0>;
}

export interface Item extends NewItem {
  id: i32;
}

export const list = query(async (_ctx: Ctx, _: null): Promise<Item[]> =>
  await sql<Item>`select id, name, units from items order by id`);

export const add = formAction(
  async (_ctx, { name, units }: NewItem): Promise<void> => {
    await sql`insert into items (name, units) values (${name}, ${units})`.exec();
  },
  { invalidates: [list] },
);
