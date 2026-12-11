# Specification 051: `rt:storage` and image transforms

**Branch**: `051-rt-storage-and-images` · **Date**: 11-12-2026 · **Status**: planned · **Milestone**: M3 · **Source**: design document section 10.3 and the `rt:storage` row of 12.1; decision D-027.

## Summary

Files uploaded by users never go into the executable. `rt:storage` stores them in S3-compatible object storage (S3,
R2, MinIO) with streaming uploads, multipart for large files and presigned URLs for direct browser uploads and
downloads; a local driver gives the same API on disk for development. The `/_rt/img` route transforms stored images
on demand (size and format) on the blocking pool, with a disk cache per core and headers for CDNs.

## User stories

### Story 1: uploads that do not pass through the server (P1)

As a developer, I want the browser to upload large files straight to storage with a presigned URL.

Independent test: a 1 GB upload with `presignPut` against MinIO; the server only signs.

### Story 2: images resized on demand (P1)

As a developer, I want `/_rt/img?src=avatar/12.jpg&w=200` to return a 200 px AVIF or WebP and cache it.

Independent test: the image route against MinIO with `Accept` variants; second requests hit the disk cache.

Acceptance scenarios:

1. Given a request for `w=200` with `Accept: image/avif`, then the response is AVIF 200 px wide with `Vary: Accept` and `Cache-Control: public, max-age=31536000, immutable`.

## Requirements

### Functional requirements

- **FR-001**: Every symbol of `contracts/api-rt-storage.md` exists with its behaviour.
- **FR-002**: The S3 client signs with SigV4, streams bodies, uses multipart uploads above 16 MiB with retries per part, and reads credentials from options, environment or the container endpoint; the container and EC2 metadata credential
  endpoints are fixed addresses reached by the internal client, so the outbound policy of 034, which applies to
  untrusted URLs, does not block them.
- **FR-003**: Presigned URLs follow SigV4 query signing with the given expiry and conditions.
- **FR-004**: Image transforms run on the blocking pool (002) with the codecs of 045; decompression bombs are refused by a pixel limit (100 megapixels by default).
- **FR-005**: `imageRoute` validates parameters against its allow-lists, fetches remote sources through the strict outbound
  policy of 034 (`strictPolicy`), caches per core on disk keyed by etag and parameters, and negotiates the format with `Accept`.
- **FR-006**: The local driver implements the same API with files and HMAC-signed URLs.

### Success criteria

- **SC-001**: Every symbol has tests against MinIO in Docker and the local driver.
- **SC-002**: Upload throughput of 1 GB within 10 % of `aws s3 cp` to the same MinIO.
- **SC-003**: A cached image served in under 1 ms at p99 on loopback.

## Edge cases

- A transform request for a non-image: 415.
- An object deleted while its transform is cached: the next request after the etag check returns 404 and removes the cache entry.
