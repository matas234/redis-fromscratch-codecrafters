# Redis from scratch

A small Redis clone in Rust. I'm building it to learn Rust and how Redis works, by
following the
[CodeCrafters Redis challenge](https://codecrafters.io/challenges/redis).
It's a learning project and not meant for real use.

## Supported commands

- Basics: `PING`, `ECHO`, `SET` (with `EX`/`PX`), `GET`, `TYPE`
- Lists: `RPUSH`, `LPUSH`, `LPOP`, `BLPOP`, `LRANGE`, `LLEN`
- Streams: `XADD`, `XRANGE`, `XREAD` (with `BLOCK` and `$`)
- Counters: `INCR`
- Server: `INFO` (replication section)
- Transactions: `MULTI`, `EXEC`, `DISCARD`, `WATCH`, `UNWATCH`

Type command names in capitals. The server rejects `ping`.

## Running it

You need a recent stable Rust toolchain. CodeCrafters builds the project with 1.96.

```sh
cargo run --release
```

The server listens on `127.0.0.1:6379`. Pass `--port` to use another port:

```sh
cargo run --release -- --port 6380
```

Stop any local Redis that already uses the port, then connect with `redis-cli` from a
second terminal (add `-p 6380` if you changed the port):

```sh
redis-cli SET greeting hello
redis-cli GET greeting
```

To start a replica, point it at a running master. It connects and runs the first
steps of the replication handshake (`PING`, `REPLCONF`, `PSYNC`). It doesn't copy
data yet.

```sh
cargo run --release -- --port 6380 --replicaof "127.0.0.1 6379"
```

To watch a blocking read, start this in one terminal:

```sh
redis-cli XREAD BLOCK 0 STREAMS events '$'
```

and add an entry from another:

```sh
redis-cli XADD events '*' kind signup
```

## How it works

The server uses the standard library for networking and threads. Each client gets its
own thread, and all of them share one database behind a `Mutex`. A `Condvar` wakes
clients waiting in `BLPOP` or `XREAD`.

| Path | Contents |
|---|---|
| `src/main.rs` | TCP listener and client threads |
| `src/server/` | startup arguments and replica handshake |
| `src/client.rs` | per-connection request loop |
| `src/command.rs` | request parsing |
| `src/commands/` | command handlers |
| `src/transaction.rs` | `MULTI` queue and `WATCH` versions |
| `src/db.rs` | stored values and expiry |
| `src/resp.rs` | reply encoding |

The server reads up to 512 bytes at a time and treats each read as one command, so
long or pipelined requests fail.
