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

`letter mcp` gives other programs read-only access to local mail through
`search_mail`, `recent_mail` and `read_message`. Under **Connected programs** in
the settings, turn on **Let programs read mail**, tick the accounts, and register
the command:

```json
{
  "mcpServers": {
    "letter": { "command": "letter", "args": ["mcp"] }
  }
}
```

- **Accounts.** Nothing is served until an account is ticked. A change counts from
  the next request on.
- **Codes and security mail.** One-time codes, sign-ins, passwords and mail that
  Letter has not examined yet are left out, unless their own tick is set. A
  program is not told that something was left out.
- **What programs read.** One line for each program and day says how much it
  searched and read, and from which accounts. The lines stay for a year. A
  program chooses its own name.

The model behind the program will see the messages it asks for.
