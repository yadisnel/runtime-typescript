import { type ActionFunctionArgs, json, type LoaderFunctionArgs, redirect } from "@remix-run/node";
import { Form, useLoaderData } from "@remix-run/react";
import invariant from "tiny-invariant";
import { Like } from "~/components/like";
import { oneBook, rename } from "~/lib/books.server";

export const loader = async ({ params }: LoaderFunctionArgs) => {
  invariant(params.id, "the route has an id");
  if (params.id === "latest") {
    throw redirect("/books");
  }
  const book = await oneBook(params.id);
  if (!book) {
    throw new Response("No such book", { status: 404 });
  }
  return json({ book });
};

export async function action({ request, params }: ActionFunctionArgs) {
  invariant(params.id, "the route has an id");
  const form = await request.formData();
  await rename(params.id, String(form.get("title")));
  return redirect(`/books/${params.id}`);
}

export default function BookPage() {
  const { book } = useLoaderData<typeof loader>();
  return (
    <article>
      <h1>{book.title}</h1>
      <Like start={book.likes} />
      <Form method="post">
        <input name="title" value={book.title} />
        <button type="submit">Rename</button>
      </Form>
    </article>
  );
}

export function ErrorBoundary() {
  return <p>Something failed</p>;
}
