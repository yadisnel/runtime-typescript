import { Store050, defaults050 } from "../../lib/m050";
import { Store097, defaults097 } from "../../lib/m097";
import { Store159, defaults159 } from "../../lib/m159";

const store050 = new Store050();
store050.add(defaults050);
const store097 = new Store097();
store097.add(defaults097);
const store159 = new Store159();
store159.add(defaults159);

export default function Page() {
  return (
    <main>
      <h1>blog/[slug]</h1>
      <ul>
        <li>{store050.describe(50)}</li>
        <li>{store097.describe(97)}</li>
        <li>{store159.describe(159)}</li>
      </ul>
    </main>
  );
}
