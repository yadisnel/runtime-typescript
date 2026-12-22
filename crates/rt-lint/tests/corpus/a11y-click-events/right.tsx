function open(): void {}
function Card(props: { onClick: () => void }) {
  return (
    <button type="button" onClick={props.onClick}>
      Open
    </button>
  );
}
export function page(rest: { role: string }) {
  return (
    <main>
      <button type="button" onClick={open}>
        Open
      </button>
      <a href="/a" onClick={open}>
        Open
      </a>
      <div role="button" tabIndex={0} onClick={open} onKeyDown={open}>
        Open
      </div>
      <div {...rest} onClick={open} />
      <div role="presentation" onClick={open} />
      <div aria-hidden="true" onClick={open} />
      <label onClick={open}>Name</label>
      <Card onClick={open} />
    </main>
  );
}
