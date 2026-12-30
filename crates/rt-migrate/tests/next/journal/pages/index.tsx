import type { GetStaticProps, NextPage } from "next";
import Head from "next/head";
import { Card } from "../components/card";
import { allEntries, type Entry } from "../lib/entries";

type Props = { entries: Entry[] };

const Home: NextPage<Props> = ({ entries }) => {
  return (
    <main>
      <Head>
        <title>Journal</title>
        <meta name="description" content="What happened each day" />
      </Head>
      {entries.map((entry) => <Card key={entry.id} entry={entry} />)}
    </main>
  );
};

export const getStaticProps: GetStaticProps<Props> = async () => {
  const entries = await allEntries();
  return { props: { entries }, revalidate: 60 };
};

export default Home;
