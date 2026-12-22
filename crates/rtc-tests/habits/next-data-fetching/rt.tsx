import type { Loader, Page } from "rt:ui";

interface Data {
  name: string;
}

export const loader: Loader<{ id: string }, Data> = (ctx) => ({ name: ctx.params.id });

const Greeting: Page<Data> = (props) => <p>{props.data.name}</p>;

export default Greeting;
