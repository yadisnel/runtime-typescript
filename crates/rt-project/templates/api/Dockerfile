# The image has the executable and nothing else. Build it first, and keep the data in a folder of yours:
#
#   rt build
#   docker build -t {{name}} .
#   mkdir data
#   docker run --rm --user "$(id -u):$(id -g)" -p 8080:8080 \
#     -v "$PWD/data:/data" -e APP_DATABASE=/data/{{name}}.db {{name}}
FROM scratch
COPY dist/{{name}} /app
ENTRYPOINT ["/app"]
