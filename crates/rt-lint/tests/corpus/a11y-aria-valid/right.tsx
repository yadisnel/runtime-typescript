export function page(open: boolean, role: string, type: string, rest: { role?: string }) {
  return (
    <main aria-busy={open}>
      <button type="button" aria-expanded={open} aria-pressed="mixed">
        Menu
      </button>
      <p role={role} aria-checked="true">a</p>
      <p {...rest} aria-checked="true">a</p>
      <p role="checkbox" aria-checked={open}>a</p>
      <p role="checkbox" {...rest}>a</p>
      <p role="doc-tip">a</p>
      <p role="none presentation">a</p>
      <p aria-relevant="additions text">a</p>
      <div role="slider" aria-valuenow={0.5} aria-valuemin="-1" />
      <hr />
      <div role="separator" />
      <h2 aria-level={3}>a</h2>
      <label>
        a <input type="checkbox" role="switch" />
      </label>
      <input type={type} role="switch" aria-checked="true" aria-label="a" />
      <ul role="tablist" aria-orientation="vertical">
        <li role="tab" aria-selected="true">a</li>
      </ul>
      <video aria-label="a" muted />
    </main>
  );
}
