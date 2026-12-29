# Test images

The images of `images/` test the decoder. `reference.txt` has a line for each image, or each frame, with its name, its width,
its height, its channels and the CRC-32 of its pixels. `dwebp` gave the pixels of `own`, and `dwebp -nofancy` those of
`own_nofancy`. The pixels of the others are in the PNG files that the source keeps beside its images, which `dwebp`, Pillow
and GIMP wrote.

## Written for rt

`cwebp` of libwebp 1.6.0 wrote the files of `images/own/` from pictures made by a program, each with the options that its
name says. `lossy-*` and `alpha-*` go through each filter of the decoder, each way to store the alpha and each number of
segments. `lossless*` go through the predictors, the palettes and the cache of colours.

## Animations of the source

ImageMagick wrote `random_lossless.webp` and `random_lossy.webp`, in `images/animated/`, with these two commands.

```
convert -delay 10 -size 64x63 xc: xc: xc: +noise Random -define webp:lossless=true random_lossless.webp
convert -delay 15 -size 99x87 xc: xc: xc: xc: +noise Random -define webp:lossless=false random_lossy.webp
```

`dispose_background.webp` is an opaque rectangle moving over a transparent canvas, that
Pillow wrote with the animations of libwebp. Frames after the first are opaque lossy sub-frames, and
each previous frame is disposed to the background:
```python
frames = []
for i in range(6):
    im = Image.new("RGBA", (200, 150), (0, 0, 0, 0))
    ImageDraw.Draw(im).rectangle([i * 20, i * 10, i * 20 + 60, i * 10 + 40], fill=(255, i * 40, 0, 255))
    frames.append(im)
frames[0].save("dispose_background.webp", save_all=True, append_images=frames[1:], duration=100, loop=0)
```

`reset_animation.webp` has three solid 2x2 frames on a 6x2 canvas, all disposed to none and not
blended, so all three remain visible on the final canvas. Made from three 2x2 PNGs encoded
with `cwebp -lossless -exact`:
```
webpmux -frame red.webp +100+0+0+0-b -frame green.webp +100+2+0+0-b -frame blue.webp +100+4+0+0-b -loop 0 -bgcolor 0,0,0,0 -o reset_animation.webp
```

## Defects reported to the source

In `images/regression/`, `color_index.webp` was written by hand to repeat an error of the decoder, `tiny.webp` comes from the
[report 81](https://github.com/image-rs/image-webp/issues/81) of `image-webp`, and GIMP wrote the files with palettes of 1, 2
and 4 bits. The source does not say where `dark.webp` comes from.
