# Test images

The name of each image of `images/` says what it tests. They come from a picture made by a program. `cjpeg` of libjpeg-turbo
3.2.0 wrote them, except `cmyk.jpg`, which Pillow wrote. The PNG beside each one has the pixels that `djpeg -dct int` gives
for it, or the ones of Pillow in `cmyk.png`.
