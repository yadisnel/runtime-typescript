import { Show } from "rt:ui";
export const page = (
  <main>
    <h1>a</h1>
    <section>
      <h3>b</h3> {/* finds lint::a11y-heading-order */}
    </section>
    <Show when={true}>
      <h5>c</h5> {/* finds lint::a11y-heading-order */}
    </Show>
  </main>
);
