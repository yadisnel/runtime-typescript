import { Store022, defaults022 } from "../lib/m022";
import { Store124, defaults124 } from "../lib/m124";
import { Store138, defaults138 } from "../lib/m138";

const store022 = new Store022();
store022.add(defaults022);
const store124 = new Store124();
store124.add(defaults124);
const store138 = new Store138();
store138.add(defaults138);

export default function Page() {
  return (
    <main>
      <h1>pricing</h1>
      <ul>
        <li>{store022.describe(22)}</li>
        <li>{store124.describe(124)}</li>
        <li>{store138.describe(138)}</li>
      </ul>
    </main>
  );
}
