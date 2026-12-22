# Contract: `rt:storage`

Exports of `rt:storage` and the image helpers.

### `storage.s3`

```ts
function s3(options: { bucket: string; region?: string; endpoint?: string; accessKeyId?: string; secretAccessKey?: string; sessionToken?: string; forcePathStyle?: boolean }): Bucket;
```

S3-compatible storage (AWS S3, Cloudflare R2, MinIO) with SigV4 signing (D-027); credentials from the options or the standard `AWS_*` variables and the container credential endpoint.

Without `endpoint` the bucket goes in the name of the machine, and in the path when its name has a dot, because the
certificate of AWS does not cover such a name. With `endpoint` it goes in the path, as MinIO and R2 take it.
`forcePathStyle` changes either of them. The region is `us-east-1` when nothing gives another one.

A key has 1 to 1,024 bytes and no `.` or `..` between its slashes: a program on the way takes them out of the path, and the
key would be another one. The values of the headers and of the metadata are printable ASCII.

### `storage.local`

```ts
function local(dir: string): Bucket;
```

Files on disk with the same API, for development and tests.

### `Bucket.prototype.put`

```ts
put(key: string, body: Bytes | Uint8Array | string | ReadableStream<Uint8Array>, options?: { contentType?: string; cacheControl?: string; metadata?: HashMap<string, string> }): Promise<{ etag: string }>;
```

Streams; multipart upload above 16 MiB, with four parts on their way at the same time and four attempts for each request.
An upload that fails is aborted, so its parts are not kept in the bucket. When the length of the body is not known, the
parts double their length every 1,000 parts, because an upload has 10,000 parts at most. R2 asks for parts of the same
length, so a stream of more than 16 GB needs a known length there.

### `Bucket.prototype.get`

```ts
get(key: string, options?: { range?: [i64, i64] }): Promise<StoredObject | null>;
```

`StoredObject` has `body` (a stream), `size`, `contentType`, `etag`, `lastModified`, `metadata`.

### `Bucket.prototype.head`

```ts
head(key: string): Promise<ObjectInfo | null>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Bucket.prototype.delete`

```ts
delete(key: string): Promise<void>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Bucket.prototype.deleteMany`

```ts
deleteMany(keys: string[]): Promise<void>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Bucket.prototype.list`

```ts
list(options?: { prefix?: string; delimiter?: string }): AsyncIterable<ObjectInfo>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Bucket.prototype.copy`

```ts
copy(from: string, to: string): Promise<void>;
```

Behaviour as described; errors carry the stable codes of this specification.

### `Bucket.prototype.presignGet`

```ts
presignGet(key: string, expires: Duration): string;
```

A signed URL for direct downloads.

### `Bucket.prototype.presignPut`

```ts
presignPut(key: string, expires: Duration, options?: { contentType?: string; size?: i64 }): string;
```

A signed URL for direct browser uploads. The signature covers `contentType` and `size`, so the upload has to have both as
they are. The signature of S3 has no way to give a largest size in a URL; `presignPost` does, with `maxSize`. A URL is good
for 1 second to 7 days.

### `Bucket.prototype.presignPost`

```ts
presignPost(key: string, expires: Duration, conditions?: { maxSize?: i64; contentTypePrefix?: string }): { url: string; fields: HashMap<string, string> };
```

Behaviour as described; errors carry the stable codes of this specification.

### `image.transform`

```ts
function transform(input: Bytes, options: { width?: i32; height?: i32; fit?: "cover" | "contain" | "inside"; format?: "avif" | "webp" | "jpeg" | "png"; quality?: i32 }): Promise<Bytes>;
```

Runs on the blocking pool with the codecs of 045.

### `image.probe`

```ts
function probe(input: Bytes): { format: string; width: i32; height: i32 } | null;
```

Reads the header only.

### `imageRoute`

```ts
function imageRoute(options: { source: Bucket; widths?: i32[]; formats?: ("avif" | "webp" | "jpeg")[]; cacheDir?: string; maxBytes?: i64; allowRemote?: string[] }): Handler;
```

The `/_rt/img?src=…&w=…` endpoint of section 10.3: transforms on demand on the blocking pool, caches results on disk per core keyed by source etag and parameters, sends `Cache-Control` for CDNs, refuses widths outside `widths` and remote sources outside `allowRemote`.
