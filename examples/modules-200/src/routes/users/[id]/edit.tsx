import { Store044, defaults044 } from "../../../lib/m044";
import { Store130, defaults130 } from "../../../lib/m130";
import { Store143, defaults143 } from "../../../lib/m143";

const store044 = new Store044();
store044.add(defaults044);
const store130 = new Store130();
store130.add(defaults130);
const store143 = new Store143();
store143.add(defaults143);

export default function Page() {
  return (
    <main>
      <h1>users/[id]/edit</h1>
      <ul>
        <li>{store044.describe(44)}</li>
        <li>{store130.describe(130)}</li>
        <li>{store143.describe(143)}</li>
      </ul>
    </main>
  );
}
