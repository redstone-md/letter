# 0002. Modules are MCP processes

- Status: accepted
- Date: 2026-12-27

## Context
Modules must be installed without rebuilding or restarting Letter, and the most
wanted ones connect AI services and MCP servers. Native libraries would tie
modules to one compiler version and could crash Letter. WebAssembly would
isolate them, but would exclude existing MCP servers.

## Decision
A module is a folder with a manifest and an MCP server that Letter runs as a
child process over stdio. Letter watches the folder. New modules are off until
the user enables them.

## Consequences
Any language works, a crash stays inside the module, and existing MCP servers
can be reused. Processes are not sandboxed, so permissions limit only what
Letter hands over. Every running module costs a process.
