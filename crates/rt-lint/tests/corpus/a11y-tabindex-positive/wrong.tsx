const place = 2;
export const page = (
  <main>
    <div tabIndex={1} /> {/* finds lint::a11y-tabindex-positive */}
    <div tabindex="5" /> {/* finds lint::a11y-tabindex-positive */}
    <div tabIndex={place} /> {/* finds lint::a11y-tabindex-positive */}
  </main>
);
