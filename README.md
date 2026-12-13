# Redis from scratch

A small Redis clone in Rust. I'm building it to learn Rust and how Redis works, by
following the
[CodeCrafters Redis challenge](https://codecrafters.io/challenges/redis).
It's a learning project and not meant for real use.

## Supported commands

- Basics: `PING`, `ECHO`, `SET` (with `EX`/`PX`), `GET`, `TYPE`
- Lists: `RPUSH`, `LPUSH`, `LPOP`, `BLPOP`, `LRANGE`, `LLEN`
- Streams: `XADD`, `XRANGE`

## Running it

```sh
cargo run
```

The server listens on `127.0.0.1:6379`, so you can talk to it with `redis-cli`:

```sh
redis-cli SET greeting hello
redis-cli GET greeting
```
