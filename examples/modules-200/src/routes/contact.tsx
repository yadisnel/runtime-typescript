import { Store023, defaults023 } from "../lib/m023";
import { Store029, defaults029 } from "../lib/m029";
import { Store163, defaults163 } from "../lib/m163";

const store023 = new Store023();
store023.add(defaults023);
const store029 = new Store029();
store029.add(defaults029);
const store163 = new Store163();
store163.add(defaults163);

export default function Page() {
  return (
    <main>
      <h1>contact</h1>
      <ul>
        <li>{store023.describe(23)}</li>
        <li>{store029.describe(29)}</li>
        <li>{store163.describe(163)}</li>
      </ul>
    </main>
  );
}
