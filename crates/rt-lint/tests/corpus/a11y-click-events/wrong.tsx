function open(): void {}
export const page = (
  <main>
    <div onClick={open}>Open</div> {/* finds lint::a11y-click-events */}
    <span role="button" onClick={open}>Open</span> {/* finds lint::a11y-click-events */}
    <li role="button" tabIndex={0} onClick={open}>Open</li> {/* finds lint::a11y-click-events */}
    <a onClick={open}>Open</a> {/* finds lint::a11y-click-events */}
  </main>
);
