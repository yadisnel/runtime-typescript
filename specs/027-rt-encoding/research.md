# Research: 027 `rt:encoding`

## R1. SIMD base64

- Decision: the algorithm of Muła and Lemire, "Faster Base64 encoding and decoding using AVX2 instructions" (ACM TOW 2018), written from the paper.
- Reason: an order of magnitude faster than scalar code.
