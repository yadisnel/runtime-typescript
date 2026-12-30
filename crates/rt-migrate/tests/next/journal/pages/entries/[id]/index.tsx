import type { GetStaticPaths, GetStaticProps, InferGetStaticPropsType } from "next";
import Like from "../../../components/like";
import { allEntries, entryOf } from "../../../lib/entries";

export const getStaticPaths: GetStaticPaths = async () => {
  const entries = await allEntries();
  return {
    paths: entries.map((entry) => ({ params: { id: entry.id } })),
    fallback: "blocking",
  };
};

export const getStaticProps = (async (context) => {
  const id = context.params!.id as string;
  const entry = await entryOf(id);
  if (entry === undefined) {
    return { notFound: true };
  }
  return { props: { entry } };
}) satisfies GetStaticProps;

export default function EntryPage({ entry }: InferGetStaticPropsType<typeof getStaticProps>) {
  return (
    <article>
      <h1>{entry.title}</h1>
      <p>{entry.text}</p>
      <Like id={entry.id} />
    </article>
  );
}
