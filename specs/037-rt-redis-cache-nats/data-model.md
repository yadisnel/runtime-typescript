# Data model: 037 `rt:redis`, `rt:cache` and `rt:nats`

LRU: hash table and intrusive list per core.

Redis connection: the bytes to write, the commands that wait for a reply in their order, how many of them did not leave,
and the decoder of RESP3 with the bytes that came. A reply has a limit of 512 MiB and of 128 values inside one another.

Cluster: ranges of slots with the node of each one.
