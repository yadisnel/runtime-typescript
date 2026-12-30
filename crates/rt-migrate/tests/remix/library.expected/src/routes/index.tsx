import type { Ctx } from "rt:http";
import type { JSX } from "rt:ui";
import { search } from "../app/lib/books.server.ts";

export async function loader(ctx: Ctx) {
  const url = ctx.url;
  const query = url.searchParams.get("q") ?? "";
  return { query, books: await search(query) };
}

export default function Home({ data }: { data: Awaited<ReturnType<typeof loader>> }): JSX.Element {
  const { query, books } = data;
  return (
    <main>
      <form>
        <input name="q" value={query} />
      </form>
      <ul>
        {books.map((book) => (
          <li>
            <a href={`/books/${book.id}`}>{book.title}</a>
          </li>
        ))}
      </ul>
    </main>
  );
}
