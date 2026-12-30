import { type JSX, unsafeHTML } from "rt:ui";
import { Fails } from "../cart.tsx";

/** Presses the button of the island, and says that the page ends, as when somebody leaves it. */
const left = `<script type="module">
const island = document.querySelector("rt-island");
const press = () => {
  island.querySelector("button").click();
  self.dispatchEvent(new Event("pagehide"));
};
if (island.hasAttribute("data-r")) press();
else island.addEventListener("rt:ready", press);
</script>`;

export default function Page(): JSX.Element {
  return (
    <main>
      <Fails />
      {unsafeHTML(left)}
    </main>
  );
}
