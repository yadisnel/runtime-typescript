import { Store038, defaults038 } from "../lib/m038";
import { Store057, defaults057 } from "../lib/m057";
import { Store117, defaults117 } from "../lib/m117";

const store038 = new Store038();
store038.add(defaults038);
const store057 = new Store057();
store057.add(defaults057);
const store117 = new Store117();
store117.add(defaults117);

export default function Page() {
  return (
    <main>
      <h1>about</h1>
      <ul>
        <li>{store038.describe(38)}</li>
        <li>{store057.describe(57)}</li>
        <li>{store117.describe(117)}</li>
      </ul>
    </main>
  );
}
