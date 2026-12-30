# The image has the executable and nothing else. Build it first:
#
#   rt build
#   docker build -t {{name}} .
#   docker run --rm --user 65532:65532 -p 3000:3000 {{name}}
FROM scratch
COPY dist/{{name}} /app
ENTRYPOINT ["/app"]
