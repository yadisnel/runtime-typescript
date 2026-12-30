#!/bin/sh
# Runs the cases of the suite against the server of the test once it listens, and serves their report at 8080.
until python -c "import socket; socket.create_connection(('site.test', 9300), 1)" 2>/dev/null; do
  sleep 0.2
done
mkdir -p /served
wstest --mode fuzzingclient --spec /rt/client.json
# The report appears whole.
python /rt/lines.py /reports/index.json > /served/new && mv /served/new /served/cases
cd /served && exec python -m SimpleHTTPServer 8080
