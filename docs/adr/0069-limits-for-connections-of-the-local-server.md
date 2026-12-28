# 0069. Limits for connections of the local server

Date: 2026-12-28
Status: Accepted, extends [0068](0068-local-pages-on-a-network-address.md)

## Context

Since ADR 0068 a local page may listen on an address of the network. `axum::serve` has no timeout for the
request head and no cap on open connections, so any device there could send half a request on many connections
until the process had no file handles left (core#39). The token is not needed for that.

## Decision

`freemapper-web` accepts connections itself with `hyper` (`listen.rs`) instead of `axum::serve`. A client has
15 s to send a request head, also on a kept-alive connection, and at most 64 connections are open at once;
further ones wait in the backlog of the operating system. The limits hold on every address and are not options.

## Consequences

- `hyper` and `hyper-util` are direct dependencies; both were already in the tree through `axum`.
- A device that keeps connecting can still delay the page, but the process keeps its file handles.
- A slow request body is not cut off, so a large return over a weak network still arrives.
