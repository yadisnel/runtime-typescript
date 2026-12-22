+++
severity = "warning"
summary = "A video or a sound has no captions."
help = "Add a `<track kind=\"captions\">` with the text of what is said."
+++

Whoever does not hear the sound reads the captions. A video with `muted` has no sound to write down, so the rule leaves it alone.

```tsx wrong
// src/main.tsx
export const film = <video src="/film.mp4" controls />;
```

```tsx right
// src/main.tsx
export const film = (
  <video src="/film.mp4" controls>
    <track kind="captions" src="/film.vtt" srclang="en" />
  </video>
);
```
