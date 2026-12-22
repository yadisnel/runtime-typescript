export const one = (
  <html /* finds lint::a11y-html-lang */>
    <body />
  </html>
);
export const two = (
  <html lang="" /* finds lint::a11y-html-lang */>
    <body />
  </html>
);
