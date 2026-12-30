import type { GetServerSidePropsContext, InferGetServerSidePropsType } from "next";
import { Card } from "../components/card";
import { allEntries } from "../lib/entries";

export async function getServerSideProps({ query }: GetServerSidePropsContext) {
  const text = (query.q as string).toLowerCase();
  const entries = await allEntries();
  const found = entries.filter((entry) => entry.title.toLowerCase().includes(text));
  return { props: { text, found } };
}

export default function Search(props: InferGetServerSidePropsType<typeof getServerSideProps>) {
  return (
    <main>
      <form>
        <input type="search" name="q" defaultValue={props.text} />
      </form>
      {props.found.map((entry) => <Card key={entry.id} entry={entry} />)}
    </main>
  );
}
