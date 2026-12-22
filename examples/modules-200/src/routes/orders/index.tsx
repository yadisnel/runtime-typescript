import { Store051, defaults051 } from "../../lib/m051";
import { Store055, defaults055 } from "../../lib/m055";
import { Store132, defaults132 } from "../../lib/m132";

const store051 = new Store051();
store051.add(defaults051);
const store055 = new Store055();
store055.add(defaults055);
const store132 = new Store132();
store132.add(defaults132);

export default function Page() {
  return (
    <main>
      <h1>orders/index</h1>
      <ul>
        <li>{store051.describe(51)}</li>
        <li>{store055.describe(55)}</li>
        <li>{store132.describe(132)}</li>
      </ul>
    </main>
  );
}
