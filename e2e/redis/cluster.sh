#!/bin/sh
# Three masters of a cluster in one container, at 7001, 7002 and 7003 (037 FR-002). They do not say their addresses: a
# client goes to the host that it knows.
set -eu

for port in 7001 7002 7003; do
  mkdir -p "/data/$port"
  redis-server --port "$port" --dir "/data/$port" --cluster-enabled yes \
    --cluster-preferred-endpoint-type unknown-endpoint --protected-mode no --save "" &
done
until redis-cli -p 7001 ping && redis-cli -p 7002 ping && redis-cli -p 7003 ping; do sleep 0.1; done
redis-cli --cluster create 127.0.0.1:7001 127.0.0.1:7002 127.0.0.1:7003 --cluster-yes
wait
