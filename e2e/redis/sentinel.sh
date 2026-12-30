#!/bin/sh
# A master at 7101, its replica at 7102 and the Sentinel at 26379 that looks after them, in one container (037 FR-002).
# `HOST` is the name that the Sentinel gives to the clients. The password is only that of these servers.
set -eu

for port in 7101 7102; do
  mkdir -p "/data/$port"
done
redis-server --port 7101 --dir /data/7101 --requirepass secret --masterauth secret --replica-announce-ip "$HOST" \
  --save "" &
redis-server --port 7102 --dir /data/7102 --requirepass secret --masterauth secret --replica-announce-ip "$HOST" \
  --save "" --replicaof "$HOST" 7101 &
until redis-cli -p 7101 -a secret ping; do sleep 0.1; done
cat >/data/sentinel.conf <<END
port 26379
protected-mode no
sentinel resolve-hostnames yes
sentinel announce-hostnames yes
sentinel monitor main $HOST 7101 1
sentinel auth-pass main secret
sentinel down-after-milliseconds main 1000
sentinel failover-timeout main 5000
END
exec redis-sentinel /data/sentinel.conf
