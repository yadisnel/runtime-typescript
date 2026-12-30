import { json } from "@remix-run/node";
import { Outlet, useLoaderData } from "@remix-run/react";
import { count } from "~/lib/books.server";

export const loader = async () => json({ total: await count() });

export default function Books() {
  const { total } = useLoaderData<typeof loader>();
  return (
    <section>
      <p>{total} books</p>
      <Outlet />
    </section>
  );
}
