# 0068. A local page may listen on one address of the network

Date: 2026-12-28
Status: Accepted, extends [0020](0020-local-web-pages-shell.md)

## Context
`freemapper share` hands a project to an Android tablet over the local network (freemapper-transfer, approved by the
user on 2026-12-27). ADR 0020 binds 127.0.0.1 only, so a tablet cannot reach the server.

## Decision
- `ServeOptions::address` names the IPv4 address to listen on. The default stays 127.0.0.1, so no app changes its
  behaviour without saying so.
- All guards stay. `Host` and `Origin` must name exactly the address that is served; `localhost` is accepted only
  for 127.0.0.1.
- 0.0.0.0 is refused: the `Host` check needs one address, and the user should know which network serves the page.
- `LocalServer::address` gives the address and port, for a text the user types.
- `open_browser` still opens only 127.0.0.1. An app keeps the page that controls it there and starts a second server
  for the network, with a token of its own.

## Consequences
- The connection is not encrypted. Anyone who can listen in the network can read the token and the data; the app has to
  tell the user.
- IPv6 is left out until someone needs it.
