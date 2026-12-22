export function bar(open: boolean) {
  return (
    <nav>
      <button type="button" /* finds lint::a11y-accessible-name */ />
      <button type="button" /* finds lint::a11y-accessible-name */>
        <svg />
      </button>
      <button type="button" /* finds lint::a11y-accessible-name */>
        <span aria-hidden="true">x</span>
      </button>
      <a href="/home" /* finds lint::a11y-accessible-name */>
        <img src="/home.svg" alt="" />
      </a>
      <a href="/more" /* finds lint::a11y-accessible-name */>
        {open && <svg />}
      </a>
      <button type="button" aria-label=" " /* finds lint::a11y-accessible-name */>{""}</button>
      <div role="button" tabIndex={0} /* finds lint::a11y-accessible-name */ />
      <input type="button" /* finds lint::a11y-accessible-name */ />
    </nav>
  );
}
