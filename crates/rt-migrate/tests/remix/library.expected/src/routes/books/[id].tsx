import { type Ctx, HttpError } from "rt:http";
import type { JSX } from "rt:ui";
import { Like } from "../../app/components/like.tsx";
import { oneBook, rename } from "../../app/lib/books.server.ts";

export const loader = async (ctx: Ctx<{ id: string }>) => {
  if (ctx.params.id === "latest") {
    return ctx.redirect("/books");
  }
  const book = await oneBook(ctx.params.id);
  if (!book) {
    throw new HttpError(404, "No such book");
  }
  return { book };
};

export async function POST(ctx: Ctx<{ id: string }>) {
  const form = await ctx.req.formData();
  await rename(ctx.params.id, String(form.get("title")));
  return ctx.redirect(`/books/${ctx.params.id}`);
}

export default function BookPage({ data }: { data: Exclude<Awaited<ReturnType<typeof loader>>, Response> }): JSX.Element {
  const { book } = data;
  return (
    <article>
      <h1>{book.title}</h1>
      <Like start={book.likes} />
      <form method="post">
        <input name="title" value={book.title} />
        <button type="submit">Rename</button>
      </form>
    </article>
  );
}

export function ErrorBoundary() {
  return <p>Something failed</p>;
}
