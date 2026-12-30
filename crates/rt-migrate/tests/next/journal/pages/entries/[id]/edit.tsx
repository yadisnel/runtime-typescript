import type { GetServerSideProps } from "next";
import { useRouter } from "next/router";
import { type Entry, entryOf } from "../../../lib/entries";

type Props = { entry: Entry; theme: string };

export const getServerSideProps: GetServerSideProps<Props> = async ({ params, req, res }) => {
  const user = req.cookies.user;
  if (user === undefined) {
    return { redirect: { destination: "/login", permanent: false } };
  }
  const entry = await entryOf(params?.id as string);
  if (entry === undefined) {
    return { notFound: true };
  }
  res.setHeader("cache-control", "private");
  return { props: { entry, theme: req.cookies.theme ?? "light" } };
};

export default function Edit({ entry, theme }: Props) {
  const router = useRouter();
  return (
    <form method="post" action={`/api/entries/${router.query.id}`} className={theme}>
      <label htmlFor="title">Title</label>
      <input id="title" name="title" defaultValue={entry.title} />
      <button>Save</button>
    </form>
  );
}
