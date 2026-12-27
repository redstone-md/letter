"""A complete Letter module: an MCP server on stdio, standard library only."""

import json
import math
import sys

TOOL = {
    "name": "count",
    "description": "Count words and estimate the reading time.",
    "inputSchema": {
        "type": "object",
        "properties": {
            "body": {"type": "string"},
            "words_per_minute": {"type": "string"},
        },
        "required": ["body"],
    },
}


def count(arguments: dict) -> str:
    words = len(arguments["body"].split())
    minutes = math.ceil(words / int(arguments.get("words_per_minute", "200")))
    return f"{words} words, about {minutes} min"


def handle(method: str, params: dict) -> dict | None:
    if method == "initialize":
        return {
            "protocolVersion": params["protocolVersion"],
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "word-count", "version": "1.0.0"},
        }
    if method == "tools/list":
        return {"tools": [TOOL]}
    if method == "tools/call":
        text = count(params["arguments"])
        return {"content": [{"type": "text", "text": text}]}
    return None


for line in sys.stdin:
    request = json.loads(line)
    if "id" not in request:
        continue  # Notifications expect no answer.
    result = handle(request["method"], request.get("params", {}))
    answer = {"jsonrpc": "2.0", "id": request["id"]}
    if result is None:
        answer["error"] = {"code": -32601, "message": "method not found"}
    else:
        answer["result"] = result
    print(json.dumps(answer), flush=True)
