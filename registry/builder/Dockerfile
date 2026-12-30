# The image of the containers where the registry checks, builds and tests packages (061 FR-002, FR-003).
#
#   docker build --build-context toolchain=<folder of an rt toolchain for the architecture> -t rt-registry-builder registry/builder
#
# The registry gives each container its limits, its network and its user (src/server/sandbox.ts).
FROM debian:trixie-slim

RUN apt-get update \
  && apt-get install --yes --no-install-recommends ca-certificates zstd \
  && rm -rf /var/lib/apt/lists/*

COPY --from=toolchain . /opt/rt/
COPY --chmod=0755 common.sh verify.sh build.sh test.sh /opt/registry/

# `/work/in` is written by the engine, and nobody in the container changes it.
RUN mkdir -p /work/in /work/out /work/space /home/builder \
  && chown -R 10001:10001 /work/out /work/space /home/builder

ENV PATH=/opt/rt/bin:/usr/local/bin:/usr/bin:/bin HOME=/home/builder NO_COLOR=1
USER 10001:10001
WORKDIR /work
