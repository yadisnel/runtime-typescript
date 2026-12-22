export const page = (
  <main>
    <video src="/a.mp4" /* finds lint::a11y-media-captions */ />
    <audio src="/a.mp3" /* finds lint::a11y-media-captions */>
      <source src="/a.ogg" />
    </audio>
    <video src="/a.mp4" muted={false} /* finds lint::a11y-media-captions */>
      <track kind="chapters" src="/a.vtt" />
    </video>
  </main>
);
