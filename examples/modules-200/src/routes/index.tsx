import { Store025, defaults025 } from "../lib/m025";
import { Store091, defaults091 } from "../lib/m091";
import { Store092, defaults092 } from "../lib/m092";

const store025 = new Store025();
store025.add(defaults025);
const store091 = new Store091();
store091.add(defaults091);
const store092 = new Store092();
store092.add(defaults092);

export default function Page() {
  return (
    <main>
      <h1>index</h1>
      <ul>
        <li>{store025.describe(25)}</li>
        <li>{store091.describe(91)}</li>
        <li>{store092.describe(92)}</li>
      </ul>
    </main>
  );
}
