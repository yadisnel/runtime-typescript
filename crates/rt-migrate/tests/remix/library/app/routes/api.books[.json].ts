import { type ActionFunctionArgs, json } from "@remix-run/node";
import { type NewBook, add, search } from "~/lib/books.server";

export async function loader() {
  return json(await search(""), { headers: { "cache-control": "max-age=60" } });
}

export async function action({ request }: ActionFunctionArgs) {
  const given: NewBook = await request.json();
  return json(await add(given), 201);
}
