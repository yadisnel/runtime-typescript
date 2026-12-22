export const page = (
  <main>
    <p aria-labeledby="a">a</p> {/* finds lint::a11y-aria-valid */}
    <p role="buton">a</p> {/* finds lint::a11y-aria-valid */}
    <p role="widget">a</p> {/* finds lint::a11y-aria-valid */}
    <p aria-hidden="yes">a</p> {/* finds lint::a11y-aria-valid */}
    <h2 aria-level="two">a</h2> {/* finds lint::a11y-aria-valid */}
    <p aria-relevant="text all more">a</p> {/* finds lint::a11y-aria-valid */}
    <p aria-checked="true">a</p> {/* finds lint::a11y-aria-valid */}
    <p role="note" aria-checked={true}>a</p> {/* finds lint::a11y-aria-valid */}
    <p role="checkbox">a</p> {/* finds lint::a11y-aria-valid */}
    <main role="button">a</main> {/* finds lint::a11y-aria-valid */}
    <label>
      a <input type="checkbox" aria-checked="true" /> {/* finds lint::a11y-aria-valid */}
    </label>
    <meta aria-hidden="true" /> {/* finds lint::a11y-aria-valid */}
  </main>
);
