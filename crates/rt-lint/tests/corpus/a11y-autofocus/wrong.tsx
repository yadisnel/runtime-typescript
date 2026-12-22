export const page = (
  <main>
    <input aria-label="a" autoFocus /> {/* finds lint::a11y-autofocus */}
    <input aria-label="a" autofocus={true} /> {/* finds lint::a11y-autofocus */}
  </main>
);
