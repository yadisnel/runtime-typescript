export function page(place: number) {
  return (
    <main>
      <div tabIndex={0} />
      <div tabIndex={-1} />
      <div tabIndex={place} />
      <div />
    </main>
  );
}
