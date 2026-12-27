# Modules

A module adds buttons to an open message. It is a folder with a `module.toml`
and a program in any language that speaks
[MCP](https://modelcontextprotocol.io) over stdio.

## Install

1. Open **Settings → Modules → Open the modules folder**.
2. Copy the module's folder there. It appears in the list at once.
3. Read what it asks for and switch it on.

Nothing is rebuilt or restarted. Removing the folder removes the module.

> [!WARNING]
> A module is a program with your user's rights. Letter controls which message
> data it hands over, but it does not sandbox the process: a module can read
> your files and use the network whatever its manifest says. Enable only
> modules you trust.

## Write one

[`examples/modules/word-count`](../../examples/modules/word-count) is complete
and needs only Python.

```toml
id = "word-count"
name = "Word count"
version = "1.0.0"
description = "Counts the words of a message and estimates the reading time."
permissions = ["read-body"]

[runtime]
command = "python3"
args = ["server.py"]

[[actions]]
id = "count"
title = "Word count"
result = "text"

[actions.arguments]
words_per_minute = "200"
```

| Key | Meaning |
|---|---|
| `id` | Lowercase letters, digits and hyphens |
| `permissions` | `read-headers`: `from`, `subject`, `date`. `read-body`: `body`. `network`: tells the user that data may leave the computer |
| `runtime.command` | A program on `PATH`, or a path starting with `./` inside the module |
| `runtime.args`, `runtime.env` | Arguments and environment variables |
| `actions[].id`, `title` | The button |
| `actions[].tool` | The MCP tool to call; the action's id by default |
| `actions[].result` | `text` shows the answer, `reply` puts it into the reply field |
| `actions[].arguments` | Fixed string arguments |

The tool receives the permitted fields and the fixed arguments, and answers
with text content. Any existing MCP server works if its tools accept these
arguments.

The process starts on first use and keeps running. After changing its code,
also change `version`: Letter restarts a module when its manifest changes.

## AI assistant

A built-in module, off by default. It summarises a message and drafts a reply,
which is never sent by itself. It uses any OpenAI-compatible API and by default
a local [Ollama](https://ollama.com) server, so mail stays on the computer
until another address is set.

Message text can carry instructions aimed at the model. The assistant has no
tools, so the worst result is a wrong text.

## Letter as an MCP server

`letter mcp` gives AI clients read-only access to local mail through
`search_mail`, `recent_mail` and `read_message`. Turn on **Mail access for AI
clients** in the settings first, then register the command:

```json
{
  "mcpServers": {
    "letter": { "command": "letter", "args": ["mcp"] }
  }
}
```

The client's model will see the messages it asks for.
