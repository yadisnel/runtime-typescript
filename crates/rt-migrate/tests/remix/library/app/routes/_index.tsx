import { json, type LoaderFunctionArgs } from "@remix-run/node";
import { Link, useLoaderData } from "@remix-run/react";
import { search } from "~/lib/books.server";

export async function loader({ request }: LoaderFunctionArgs) {
  const url = new URL(request.url);
  const query = url.searchParams.get("q") ?? "";
  return json({ query, books: await search(query) });
}

export default function Home() {
  const { query, books } = useLoaderData<typeof loader>();
  return (
    <main>
      <form>
        <input name="q" value={query} />
      </form>
      <ul>
        {books.map((book) => (
          <li key={book.id}>
            <Link to={`/books/${book.id}`} prefetch="intent">{book.title}</Link>
          </li>
        ))}
      </ul>
    </main>
  );
}
