import type { JSX } from "rt:ui";
import { count } from "../../app/lib/books.server.ts";

const loader = async () => ({ total: await count() });

export default async function Books({ children }: { children: JSX.Element }): Promise<JSX.Element> {
  const { total } = await loader();
  return (
    <section>
      <p>{total} books</p>
      {children}
    </section>
  );
}
