# The image has the executable and nothing else. Build it first:
#
#   rt build
#   docker build -t {{name}} .
#   docker run --rm --user 65532:65532 -p 8080:8080 {{name}}
FROM scratch
COPY dist/{{name}} /app
ENTRYPOINT ["/app"]
