import { type Ctx, HttpError, type Metadata } from "rt:http";
import type { JSX } from "rt:ui";

import styles from "../../styles/book.module.css";

interface Book {
  title: string;
}

export async function loader(ctx: Ctx<{ id: i64 }>): Promise<Book | Response> {
  switch (ctx.params.id) {
    case 1:
      return { title: "Kindred <1>" };
    case 2:
      return ctx.redirect("/books/1");
    default:
      throw new HttpError(404, "No book");
  }
}

export async function generateMetadata(ctx: Ctx<{ id: string }>): Promise<Metadata> {
  return { title: `Book ${ctx.params.id}`, alternates: { canonical: ctx.url.pathname } };
}

export function POST(ctx: Ctx<{ id: i64 }>): Response {
  return ctx.text(`bought ${ctx.params.id}`);
}

export default function BookPage({ data }: { data: Book }): JSX.Element {
  return <h1 class={styles.title}>{data.title}</h1>;
}
