# Contracts

A contract is any shape that crosses a process: app to server (REST, WebSocket), server to
connector, server to MCP clients, and documents stored by the server (workspaces, drawings,
settings). Contracts are types in `zt-protocol` and the server's matching models.

Rules:

1. A field is added as optional; readers ignore fields they do not know.
2. Removing or changing the meaning of a field is a new version of the type, with both read
   during a transition.
3. Stored documents carry a version and are upgraded on read, never rewritten in place without
   a revision.
4. Every contract change is written in the type's doc comment and in CHANGELOG.md.
