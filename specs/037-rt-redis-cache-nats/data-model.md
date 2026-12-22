# Data model: 037 `rt:redis`, `rt:cache` and `rt:nats`

LRU: hash table and intrusive list per core.

Redis connection: the bytes to write, the commands that wait for a reply in their order, how many of them did not leave,
and the decoder of RESP3 with the bytes that came. A reply has a limit of 512 MiB and of 128 values inside one another.

Cluster: ranges of slots with the node of each one.

NATS client: the subscriptions with their group and the messages that are missing, the requests by the last part of the
subject of their reply, who waits for each `PONG`, and up to 8 MiB of messages published without a connection.

Consumer of JetStream: the messages of a batch that are on their way. When half of them or less are missing, the client
asks for those that complete it.
