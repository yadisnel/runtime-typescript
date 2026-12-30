import { type JSX, Meta, Title } from "rt:ui";
import { Card } from "../components/card.tsx";
import { allEntries, type Entry } from "../lib/entries.ts";

type Props = { entries: Entry[] };

const Home = ({ data: { entries } }: { data: Props }): JSX.Element => {
  return (
    <main>
        <Title>Journal</Title>
        <Meta name="description" content="What happened each day" />
      {entries.map((entry) => <Card entry={entry} />)}
    </main>
  );
};

export const revalidate = "60s";

export const loader = async () => {
  const entries = await allEntries();
  return { entries };
};

export default Home;
