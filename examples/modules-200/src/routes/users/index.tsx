import { Store044, defaults044 } from "../../lib/m044";
import { Store063, defaults063 } from "../../lib/m063";
import { Store066, defaults066 } from "../../lib/m066";

const store044 = new Store044();
store044.add(defaults044);
const store063 = new Store063();
store063.add(defaults063);
const store066 = new Store066();
store066.add(defaults066);

export default function Page() {
  return (
    <main>
      <h1>users/index</h1>
      <ul>
        <li>{store044.describe(44)}</li>
        <li>{store063.describe(63)}</li>
        <li>{store066.describe(66)}</li>
      </ul>
    </main>
  );
}
