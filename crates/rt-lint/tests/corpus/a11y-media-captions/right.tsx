function Tracks() {
  return <track kind="captions" src="/a.vtt" />;
}
export function page(kind: string, tracks: unknown, rest: { muted: boolean }) {
  return (
    <main>
      <video src="/a.mp4">
        <track kind="captions" src="/a.vtt" />
      </video>
      <video src="/a.mp4">
        <track kind={kind} src="/a.vtt" />
      </video>
      <video src="/a.mp4">
        <Tracks />
      </video>
      <video src="/a.mp4">{tracks}</video>
      <video src="/a.mp4" muted />
      <video src="/a.mp4" {...rest} />
    </main>
  );
}
