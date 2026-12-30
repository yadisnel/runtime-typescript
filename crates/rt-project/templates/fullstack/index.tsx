import type { Ctx } from "rt:http";
import { Field, Form, type JSX } from "rt:ui";

import { add, type Item, list } from "../server/items.server.ts";

export async function loader(ctx: Ctx): Promise<Item[]> {
  return await list.call(ctx, null);
}

export default function Home({ data }: { data: Item[] }): JSX.Element {
  return (
    <>
      <h1>Items</h1>
      <ul>{data.map(({ name, units }) => <li>{name}: {units}</li>)}</ul>
      <Form action={add}>
        <Field name="name" label="Name" required />
        <Field name="units" label="Units" type="number" min={0} value="1" required />
        <button type="submit">Add</button>
      </Form>
    </>
  );
}
