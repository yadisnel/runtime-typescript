// The tasks of a person. Nobody reads or changes those of somebody else.
import { action, type Ctx, formAction, HttpError, query, redirect } from "rt:http";
import { sql } from "rt:sql";
import type { MaxLength, MinLength } from "rt:validate";

import { who } from "./people.ts";

export interface Task {
  id: string;
  title: string;
  done: boolean;
}

type Title = string & MinLength<1> & MaxLength<200>;

const NOT_FOUND = 404;

export const list = query(async (ctx: Ctx, _: null): Promise<Task[]> => {
  const { id } = who.require(ctx);
  return await sql<Task>`select id, title, done from tasks where owner = ${id} order by rowid`;
});

export const read = query(async (ctx: Ctx, id: string): Promise<Task> => {
  const owner = who.require(ctx).id;
  const found = await sql<Task>`
    select id, title, done from tasks where id = ${id} and owner = ${owner}
  `.maybeOne();
  if (found === undefined) {
    throw new HttpError(NOT_FOUND);
  }
  return found;
});

export const create = formAction(
  async (ctx, { title }: { title: Title }): Promise<void> => {
    const { id } = who.require(ctx);
    await sql`
    insert into tasks (id, owner, title) values (${crypto.randomUUID()}, ${id}, ${title})
  `.exec();
  },
  { invalidates: [list] },
);

interface Change {
  id: string;
  title: Title;
  done?: boolean;
}

export const update = formAction(
  async (ctx, { id, title, done = false }: Change): Promise<void> => {
    const owner = who.require(ctx).id;
    const { rowsAffected } = await sql`
    update tasks set title = ${title}, done = ${done} where id = ${id} and owner = ${owner}
  `.exec();
    if (rowsAffected === 0) {
      throw new HttpError(NOT_FOUND);
    }
    redirect("/tasks");
  },
  { invalidates: [list, read] },
);

/** Says whether a task is done, and changes nothing else of it. */
export const mark = action(
  async (ctx, { id, done }: { id: string; done: boolean }): Promise<void> => {
    const owner = who.require(ctx).id;
    const { rowsAffected } = await sql`
    update tasks set done = ${done} where id = ${id} and owner = ${owner}
  `.exec();
    if (rowsAffected === 0) {
      throw new HttpError(NOT_FOUND);
    }
  },
  { invalidates: [list, read] },
);

export const remove = action(
  async (ctx, { id }: { id: string }): Promise<void> => {
    const owner = who.require(ctx).id;
    await sql`delete from tasks where id = ${id} and owner = ${owner}`.exec();
    redirect("/tasks");
  },
  { invalidates: [list] },
);
