// The conversation of everybody who has signed in, on every core.
import { channel } from "rt:core";
import { type Ctx, formAction, query, stream } from "rt:http";
import { i64 } from "rt:num";
import { sql } from "rt:sql";
import type { MaxLength, MinLength } from "rt:validate";

import { who } from "./people.ts";

export interface Message {
  id: i64;
  author: string;
  body: string;
}

const said = channel<Message>("chat");

export const recent = query(async (ctx: Ctx, _: null): Promise<Message[]> => {
  who.require(ctx);
  const last = await sql<Message>`select id, author, body from messages order by id desc limit 50`;
  return last.toReversed();
});

/** The messages after `after`, which is the last one that the page has or that the client got before it lost the connection. */
export const messages = stream(
  async function* (ctx: Ctx, { after }: { after: i64 }) {
    who.require(ctx);
    // It opens before the query, so that no message is lost between the two.
    const coming = said.messages();
    const seen = ctx.req.headers.get("last-event-id");
    let last = seen === null ? after : i64.parse(seen);
    for await (const message of sql<Message>`
      select id, author, body from messages where id > ${last} order by id
    `.stream()) {
      last = message.id;
      yield message;
    }
    for await (const message of coming) {
      if (message.id > last) {
        yield message;
      }
    }
  },
  { id: (message) => String(message.id) },
);

export const say = formAction(
  async (ctx, { body }: { body: string & MinLength<1> & MaxLength<500> }): Promise<void> => {
    const { name } = who.require(ctx);
    const message = await sql<Message>`
      insert into messages (author, body) values (${name}, ${body}) returning id, author, body
    `.one();
    await said.publish(message);
  },
  { invalidates: [recent] },
);
