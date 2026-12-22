import { Store043, defaults043 } from "../../lib/m043";
import { Store049, defaults049 } from "../../lib/m049";
import { Store127, defaults127 } from "../../lib/m127";

const store043 = new Store043();
store043.add(defaults043);
const store049 = new Store049();
store049.add(defaults049);
const store127 = new Store127();
store127.add(defaults127);

export default function Page() {
  return (
    <main>
      <h1>users/[id]</h1>
      <ul>
        <li>{store043.describe(43)}</li>
        <li>{store049.describe(49)}</li>
        <li>{store127.describe(127)}</li>
      </ul>
    </main>
  );
}
