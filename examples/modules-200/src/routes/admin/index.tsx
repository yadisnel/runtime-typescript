import { Store029, defaults029 } from "../../lib/m029";
import { Store130, defaults130 } from "../../lib/m130";
import { Store140, defaults140 } from "../../lib/m140";

const store029 = new Store029();
store029.add(defaults029);
const store130 = new Store130();
store130.add(defaults130);
const store140 = new Store140();
store140.add(defaults140);

export default function Page() {
  return (
    <main>
      <h1>admin/index</h1>
      <ul>
        <li>{store029.describe(29)}</li>
        <li>{store130.describe(130)}</li>
        <li>{store140.describe(140)}</li>
      </ul>
    </main>
  );
}
