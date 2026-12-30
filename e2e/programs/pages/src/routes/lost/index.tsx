import { type JSX, notFound } from "rt:ui";

export async function loader(): Promise<string> {
  await new Promise<void>((resolve) => {
    setTimeout(resolve, 50);
  });
  return notFound();
}

export default function Page({ data }: { data: string }): JSX.Element {
  return <p>{data}</p>;
}
