# Contract: `rt:storage`

Exports of `rt:storage` and the image helpers.

### `StorageError`

```ts
class StorageError extends Error { code: string }
```

The error of everything here. `code` is one of the codes: `ERR_STORAGE_CONFIG`, `ERR_STORAGE_CREDENTIALS`,
`ERR_STORAGE_KEY`, `ERR_STORAGE_OPTIONS`, `ERR_STORAGE_NETWORK`, `ERR_STORAGE_DENIED`, `ERR_STORAGE_NOT_FOUND`,
`ERR_STORAGE_SERVER`, `ERR_STORAGE_FILE`, `ERR_STORAGE_SIGNATURE`, `ERR_STORAGE_CLOSED` and those of the images.

### `storage.s3`

```ts
function s3(options: { bucket: string; region?: string; endpoint?: string; accessKeyId?: string; secretAccessKey?: string; sessionToken?: string; forcePathStyle?: boolean }): Bucket;
```

S3-compatible storage (AWS S3, Cloudflare R2, MinIO) with SigV4 signing; credentials from the options or the standard `AWS_*` variables the credential endpoint
of the container and that of the EC2 machine, in that order. Those of an endpoint are asked again before they end.

Without `endpoint` the bucket goes in the name of the machine, and in the path when its name has a dot, because the
certificate of AWS does not cover such a name. With `endpoint` it goes in the path, as MinIO and R2 take it.
`forcePathStyle` changes either of them. The region is `us-east-1` when nothing gives another one.

A key has 1 to 1,024 bytes and no `.` or `..` between its slashes: a program on the way takes them out of the path, and the
key would be another one. The values of the headers and of the metadata are printable ASCII.

### `storage.local`

```ts
function local(dir: string, options?: { url?: string }): Bucket;
```

Files on disk with the same API, for development and tests. An object is in its place with all its bytes or it is not there,
also when several cores or processes use the folder. `list` reads all the folder for each page. `url` is the path of the
route that has `localRoute`, `/_rt/storage` when nobody gives it.

### `localRoute`

```ts
function localRoute(bucket: Bucket): (ctx: Ctx) => Promise<Response>;
```

Answers the signed addresses of a bucket of `storage.local`, in a route that ends in `[...key]`: with the usual `url`, the
file `routes/_rt/storage/[...key].ts` with `export const GET`, `PUT` and `POST`. The secret of the signatures is in the folder of
the bucket. An address whose signature is not right or whose time is over gets a 403, as does an upload with another type,
and one with more bytes than were signed a 413. The answers have `Content-Security-Policy: sandbox; default-src 'none'` and
`X-Content-Type-Options: nosniff`, because a page that a user uploaded would otherwise run as one of the program. A browser
saves the object, with `Content-Disposition: attachment`, unless its type is one of `[storage] inline_types`, which are AVIF,
GIF, JPEG, PNG and WebP when the project gives none. An SVG may have code, so it is not among them. The body of an upload is within `limits.body` unless the route has
`bodyLimit`.

### `Bucket.prototype.put`

```ts
put(key: string, body: Bytes | Uint8Array | string | ReadableStream<Uint8Array>, options?: { contentType?: string; cacheControl?: string; metadata?: HashMap<string, string>; size?: i64 }): Promise<{ etag: string }>;
```

Streams; multipart upload above 16 MiB, with four parts on their way at the same time and four attempts for each request.
An upload that fails is aborted, so its parts are not kept in the bucket. When the length of the body is not known, the
parts double their length every 1,000 parts, because an upload has 10,000 parts at most. R2 asks for parts of the same
length, so a stream of more than 16 GB needs `size` there. A stream
whose bytes are not `size` is an `ERR_STORAGE_OPTIONS`, and so is a `size` below zero.

### `Bucket.prototype.get`

```ts
get(key: string, options?: { range?: [i64, i64] }): Promise<StoredObject | null>;
```

`StoredObject` is an `ObjectInfo` with `body`, a stream of the bytes. Whoever does not read them all cancels the stream, which
leaves its connection. `range` has the first and the last byte, and `size` is still that of the whole object. A range that
begins after the end, or that has a number below zero, is an `ERR_STORAGE_OPTIONS`. A server that sends nothing for 60 seconds
is an `ERR_STORAGE_NETWORK`. It is `null` when there is no object.

### `Bucket.prototype.head`

```ts
head(key: string): Promise<ObjectInfo | null>;
```

`ObjectInfo` has `key`, `size`, `etag`, `lastModified: Timestamp | null`, `contentType: string | null`,
`cacheControl: string | null`, `metadata` and `isPrefix`. It is `null` when there is no object.

### `Bucket.prototype.delete`

```ts
delete(key: string): Promise<void>;
```

An object that is not there is no error.

### `Bucket.prototype.deleteMany`

```ts
deleteMany(keys: string[]): Promise<void>;
```

Goes in requests of 1,000 keys, which is the most that S3 takes. When some key stays, the error has it.

### `Bucket.prototype.list`

```ts
list(options?: { prefix?: string; delimiter?: string }): AsyncIterable<ObjectInfo>;
```

In the order of the keys, 1,000 for each request. With a `delimiter`, the keys that have it after `prefix` are one entry for
each text up to it, with `isPrefix: true` and a `size` of 0; the groups of a page go after its objects. A list has no type, no
caching and no metadata, since S3 does not send them.

### `Bucket.prototype.copy`

```ts
copy(from: string, to: string): Promise<void>;
```

The copy keeps the type, the caching and the metadata. An object that is not there is an `ERR_STORAGE_NOT_FOUND`. S3 copies
objects of up to 5 GB in this way, and the copy may take 10 minutes.

### `Bucket.prototype.presignGet`

```ts
presignGet(key: string, expires: Duration): Promise<string>;
```

A signed URL for direct downloads. It is a promise because the keys may come from the endpoint of a container. Keys of that
endpoint, and any others with a session token, end at an hour of their own, and the URLs that they signed end with them.

### `Bucket.prototype.presignPut`

```ts
presignPut(key: string, expires: Duration, options?: { contentType?: string; size?: i64 }): Promise<string>;
```

A signed URL for direct browser uploads. The signature covers `contentType` and `size`, so the upload has to have both as
they are. The signature of S3 has no way to give a largest size in a URL; `presignPost` does, with `maxSize`. A URL is good
for 1 second to 7 days.

### `Bucket.prototype.presignPost`

```ts
presignPost(key: string, expires: Duration, conditions?: { maxSize?: i64; contentTypePrefix?: string }): Promise<{ url: string; fields: HashMap<string, string> }>;
```

A form for a browser: `fields` go before the `file`, and a `Content-Type` that starts with `contentTypePrefix` goes with them.

### `image.transform`

```ts
function transform(input: Bytes, options: { width?: i32; height?: i32; fit?: "cover" | "contain" | "inside"; format?: "avif" | "webp" | "jpeg" | "png"; quality?: i32 }): Promise<Bytes>;
```

Runs on the blocking pool with the codecs. With one side the other one follows it, and with none the size stays.
With both, `fit` says what happens when the proportion is another one:

- `cover`, the usual one, fills the place and cuts the same at the two sides that are left over.
- `contain` keeps the whole image in the middle of the place, with clear pixels around it.
- `inside` keeps the whole image, and the result is no larger than it.

An image smaller than the place grows. Without `format` the file keeps its own, and a GIF becomes a PNG. `quality` goes from
1 to 100 and is 80 when it is not given; a PNG loses nothing with any of them. A JPEG has no clear pixels, so they become
white. Of an image that moves only the first frame is kept, and a photograph is turned as its Exif says.

It fails with a `StorageError` whose `code` is `ERR_IMAGE_INPUT`, which is also that of a JPEG of more than 100 scans (a
progressive one has about 10), `ERR_IMAGE_TOO_LARGE` for more than 100 megapixels before or after or a side of
more than 65,535 pixels, or `ERR_IMAGE_OPTIONS`. An AVIF is not taken as `input`, since rt does not read its colours: it
fails with the error of an image that cannot be read.

### `image.probe`

```ts
function probe(input: Bytes): { format: string; width: i32; height: i32 } | null;
```

Reads the header only. The size is the one that is seen, after the turn that an Exif asks for. It is `null` for bytes that are
no PNG, JPEG, GIF, WebP or AVIF.

### `imageRoute`

```ts
function imageRoute(options: { source: Bucket; widths?: i32[]; formats?: ("avif" | "webp" | "jpeg")[]; cacheDir?: string; maxBytes?: i64; allowRemote?: string[] }): (ctx: Ctx) => Promise<Response>;
```

Answers `?src=…&w=…`, with the name `/_rt/img` when it is in `routes/_rt/img.ts`. `src` is a key of `source`, or an address of
`allowRemote`. `w` is one of `widths`; an image that is less wide keeps its width.

The format is the first one of `formats`, which are AVIF and WebP, that the `Accept` of the request takes. When it takes none,
a JPEG stays one and the others become a PNG. Each answer has `Vary: Accept` and
`Cache-Control: public, max-age=31536000, immutable`.

An image is made once and its file stays in `cacheDir`, `.rt/cache/images` when nobody gives another one. Its name comes from
`src`, the tag of the image, the width and the format, and all the cores use the same files. Each core takes the tag of an
image as it was for 60 seconds. After them it asks for it, and when the image has changed or is gone its files are deleted.
The tag of an image of another server comes from its `ETag`, its `Last-Modified` and its `Content-Length`. With none of them a
change of the image is not seen, and its files stay until somebody deletes `cacheDir`.

An element of `allowRemote` is a host, as `images.example.com`, or an address that ends in a slash and is how those of the
images start. They go with the policy `strictPolicy()`, so only over HTTPS, to public addresses and with no redirect to
another host.

| Status | When |
| --- | --- |
| 400 | `src` or `w` is missing or is not allowed |
| 404 | There is no such image |
| 413 | The file has more than `maxBytes`, 32 MiB by default, or the image more than 100 megapixels or a side of more than 65,535 pixels |
| 415 | The file is no image that is known |
| 502 | The server of the image answers with an error |
