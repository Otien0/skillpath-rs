# Session 1, subagent 1: web-fetch: Read Claude Code hooks docs

### User

Read https://code.claude.com/docs/en/hooks (and https://docs.claude.com/en/docs/claude-code/hooks if the first fails) and report precisely, with exact JSON examples copied from the page:
1. The settings.json "hooks" structure (event names, matcher syntax incl. matching multiple tools like "Edit|Write", "type":"command", "command", "timeout").
2. The JSON passed on stdin to PreToolUse and PostToolUse hooks (field names: tool_name, tool_input fields for Bash, Write, Edit, MultiEdit, Read; cwd; etc.).
3. How a PreToolUse hook blocks a tool call: exit code 2 + stderr semantics, AND the JSON output form (hookSpecificOutput with permissionDecision "deny" and permissionDecisionReason). Exact field names.
4. How a PostToolUse hook feeds an error back to Claude (exit code 2 stderr, or JSON "decision":"block" with "reason"; additionalContext).
5. The $CLAUDE_PROJECT_DIR env var and how to reference project scripts in the command.
6. Any notes about Windows / which shell runs hook commands.
Be exact; quote the page.

**Tool call: `WebFetch`**

```
{
  "url": "https://code.claude.com/docs/en/hooks",
  "prompt": "Extract verbatim, with exact JSON examples and exact quotes: (1) settings.json \"hooks\" structure, event names, matcher syntax (including multiple tools like \"Edit|Write\"), \"type\": \"command\", \"command\", \"timeout\" fields; (2) the JSON passed on stdin to PreToolUse and PostToolUse hooks (tool_name, tool_input fields for Bash, Write, Edit, MultiEdit, Read, cwd, etc.); (3) how PreToolUse blocks a tool call: exit code 2 and stderr semantics, and the JSON output form with hookSpecificOutput, permissionDecision \"deny\", permissionDecisionReason; (4) how PostToolUse feeds errors back to Claude: exit code 2 stderr, or JSON \"decision\": \"block\" with \"reason\", and additionalContext; (5) $CLAUDE_PROJECT_DIR and how project scripts are referenced; (6) any Windows notes or which shell runs hook commands."
}
```

**Tool call: `WebFetch`**

```
{
  "url": "https://docs.claude.com/en/docs/claude-code/hooks",
  "prompt": "Extract verbatim, with exact JSON examples and exact quotes: (1) settings.json \"hooks\" structure, event names, matcher syntax (including multiple tools like \"Edit|Write\"), \"type\": \"command\", \"command\", \"timeout\" fields; (2) the JSON passed on stdin to PreToolUse and PostToolUse hooks (tool_name, tool_input fields for Bash, Write, Edit, MultiEdit, Read, cwd, etc.); (3) how PreToolUse blocks a tool call: exit code 2 and stderr semantics, and the JSON output form with hookSpecificOutput, permissionDecision \"deny\", permissionDecisionReason; (4) how PostToolUse feeds errors back to Claude; (5) $CLAUDE_PROJECT_DIR and how project scripts are referenced; (6) Windows notes or which shell runs hook commands."
}
```

**Result:**

```
REDIRECT DETECTED: The URL redirects to a location that was not fetched automatically.

    Original URL: https://docs.claude.com/en/docs/claude-code/hooks
    Redirect URL (from the server's Location header -- server-supplied, not verified): https://code.claude.com/docs/en/hooks
    Status: 301 Moved Permanently
```

**Result:**

```
Fetched https://code.claude.com/docs/en/hooks (HTTP 200 OK, text/markdown, 299943 characters, truncated to the first 39950, then a model-extracted summary of the rest; the final 159993 characters were not read -- to read on, call WebFetch again with the same url and offset: 139950).
<fetched-web-content>
> ## Documentation Index
> Fetch the complete documentation index at: https://code.claude.com/docs/llms.txt
> Use this file to discover all available pages before exploring further.

# Hooks reference

> Reference for Claude Code hook events, configuration schema, JSON input/output formats, exit codes, async hooks, HTTP hooks, prompt hooks, and MCP tool hooks.

> [!TIP]
>
> For a quickstart guide with examples, see [Automate actions with hooks](https://code.claude.com/docs/en/hooks-guide.md).

Hooks are user-defined shell commands, HTTP endpoints, MCP tool calls, LLM prompts, or subagents that execute automatically at specific points in Claude Code's lifecycle. Claude Code fires the same hook events wherever it runs: sessions in the terminal, IDE extensions, the [Desktop app](https://code.claude.com/docs/en/desktop-quickstart.md), and [cloud sessions](https://code.claude.com/docs/en/claude-code-on-the-web.md). Use this reference to look up event schemas, configuration options, JSON input/output formats, and advanced features like async hooks, HTTP hooks, and MCP tool hooks.

A plugin can also register hooks as JavaScript functions that Claude Code calls in its own process, which can draw in the interface as well as act on events. A plugin that does is a [mod](https://code.claude.com/docs/en/plugins/mods/overview.md), and those function hooks are covered in [React to events](https://code.claude.com/docs/en/plugins/mods/events.md) rather than here. The hooks on this page keep working alongside mods.

## Hook lifecycle

Claude Code runs hooks at specific points during a session. When an event fires and a matcher matches, Claude Code passes JSON context about the event to your hook handler. For command hooks, input arrives on stdin. For HTTP hooks, it arrives as the POST request body. Your handler can then inspect the input, take action, and optionally return a decision.

Events fall into three cadences:

* per session: `SessionStart` and `SessionEnd`
* per turn: `UserPromptSubmit`, `Stop`, and `StopFailure`
* on every tool call inside the agentic loop: `PreToolUse` and `PostToolUse`, except [`EndConversation`](https://code.claude.com/docs/en/tools-reference#endconversation-tool-behavior) calls, which skip both

![Hook lifecycle diagram showing optional Setup feeding into SessionStart, then a per-turn loop containing UserPromptSubmit, UserPromptExpansion for slash commands, the nested agentic loop (PreToolUse, PermissionRequest, PostToolUse, PostToolUseFailure, PostToolBatch, SubagentStart/Stop, TaskCreated, TaskCompleted), and Stop or StopFailure, followed by TeammateIdle, PreCompact, PostCompact, and SessionEnd, with Elicitation and ElicitationResul
... [44148 more characters not shown]
```

### Agent

The first page read was cut off before the PreToolUse and PostToolUse sections, so I'll read the next chunk of the same page.

**Tool call: `WebFetch`**

```
{
  "url": "https://code.claude.com/docs/en/hooks",
  "offset": 39950,
  "prompt": "Extract verbatim, with exact JSON examples and exact quotes: the PreToolUse and PostToolUse sections. Include the stdin JSON fields (tool_name, tool_input fields for Bash, Write, Edit, MultiEdit, Read, cwd, hook_event_name, etc.), the exit code 2 / stderr semantics, the hookSpecificOutput JSON with permissionDecision and permissionDecisionReason, the PostToolUse decision \"block\" / reason and additionalContext, and any text about $CLAUDE_PROJECT_DIR, Windows, or which shell runs hook commands."
}
```

**Result:**

````
Fetched https://code.claude.com/docs/en/hooks (HTTP 200 OK, text/markdown, 299943 characters, truncated to the first 39950 from character 39950, then a model-extracted summary of the rest; the final 120043 characters were not read -- to read on, call WebFetch again with the same url and offset: 179900).
<fetched-web-content>
ning.

#### HTTP hook fields

In addition to the [common fields](#common-fields), HTTP hooks accept these fields:

| Field | Required | Description |
| :- | :- | :- |
| `url` | yes | URL to send the POST request to |
| `headers` | no | Additional HTTP headers as key-value pairs. Values support environment variable interpolation using `$VAR_NAME` or `${VAR_NAME}` syntax. Only variables listed in `allowedEnvVars` are resolved |
| `allowedEnvVars` | no | List of environment variable names that may be interpolated into header values. References to unlisted variables are replaced with empty strings. Required for any env var interpolation to work |
| `onFailure` | no | Whether the action that triggered the hook goes ahead when the hook fails: `"continue"` or `"block"`. See [Block the action when a hook fails](#block-the-action-when-a-hook-fails) for `"block"` and for leaving the field unset. Requires Claude Code v2.1.295 or later |

Claude Code sends the hook's [JSON input](#hook-input-and-output) as the POST request body with `Content-Type: application/json`. The response body uses the same [JSON output format](#json-output) as command hooks.

Error handling differs from command hooks; see [HTTP response handling](#http-response-handling).

This example sends each `PreToolUse` event for the Bash tool to a service that checks the command, authenticating with a token from the `MY_TOKEN` environment variable:

```json theme={null}
{
  "hooks": {
    "PreToolUse": [
      {
        "matcher": "Bash",
        "hooks": [
          {
            "type": "http",
            "url": "https://hooks.example.com/pre-tool-use",
            "timeout": 30,
            "headers": {
              "Authorization": "Bearer $MY_TOKEN"
            },
            "allowedEnvVars": ["MY_TOKEN"]
          }
        ]
      }
    ]
  }
}
```

#### MCP tool hook fields

In addition to the [common fields](#common-fields), MCP tool hooks accept these fields:

| Field | Required | Description |
| :- | :- | :- |
| `server` | yes | Name of a configured MCP server. For a [plugin-bundled server](https://code.claude.com/docs/en/mcp.md#plugin-provided-mcp-servers), this is the scoped name `plugin:<plugin-name>:<server-name>`, such as `plugin:my-plugin:db`, not the bare server key |
| `tool` | yes | Name of the tool to call on that server |
| `input` | no | Arguments passed to the tool. String values support `${path}` substitution from the hook's [JSON input](#hook-input-and-output), such as `"${tool_input.file_path}"` |
| `onFailure` | no | `"continue"` or `"block"`. See [Block the action when a hook fails](#block-the-action-when-a-hook-fails) |

This example calls t
... [41479 more characters not shown]
````

**Tool call: `SubagentHandback`**

````
{
  "message": "Sources read: https://code.claude.com/docs/en/hooks (offset 0, then offset 39950). The docs.claude.com URL was not needed: it returned a 301 to https://code.claude.com/docs/en/hooks. Both chunks were truncated, and the rest was only model-summarised. The PostToolUse section was never returned verbatim, so items 2 and 4 are only partly verified (marked below).\n\n**1. settings.json \"hooks\" structure (verbatim example from the page)**\n```json\n{\n  \"hooks\": {\n    \"PostToolUse\": [\n      {\n        \"matcher\": \"Edit|Write\",\n        \"hooks\": [\n          {\n            \"type\": \"command\",\n            \"command\": \"/path/to/lint-check.sh\"\n          }\n        ]\n      }\n    ]\n  }\n}\n```\n- Three levels: event name, then matcher group (`matcher` plus inner `hooks` array), then handler objects. Hook types are `\"command\"`, `\"http\"`, `\"mcp_tool\"`, `\"prompt\"`, `\"agent\"`.\n- Command handler fields: `type` (required), `command` (required), `args` (optional; when present, `command` is exec'd directly with no shell), `timeout` (seconds; default 600 for command hooks), `if` (permission-rule syntax, e.g. `\"Bash(rm *)\"`, only on tool events), `async`, `shell`, `onFailure`, `statusMessage`, `once`.\n- Timeout quote: \"Seconds before canceling.\" Defaults: \"600 for `command`, `http`, and `mcp_tool`\". Example: `\"timeout\": 30` (in the MCP/Windows examples).\n- Matcher syntax: \"Only letters, digits, `_`, `-`, spaces, `,`, and `\\|` | Exact string, or list of exact strings separated by `\\|` or `,`\". Examples from the page: `Edit|Write`, `Edit, Write`, `Bash|PowerShell`. `\"*\"`, `\"\"`, or omitted matches all. Any other character makes the matcher a JavaScript regex (unanchored), e.g. `mcp__memory__.*`.\n- Windows example from the page (PreToolUse, `Bash|PowerShell`):\n```json\n{\n  \"hooks\": {\n    \"PreToolUse\": [\n      {\n        \"matcher\": \"Bash|PowerShell\",\n        \"hooks\": [\n          {\n            \"type\": \"command\",\n            \"if\": \"Bash(rm *)\",\n            \"command\": \"powershell.exe\",\n            \"args\": [\n              \"-NoProfile\",\n              \"-ExecutionPolicy\",\n              \"Bypass\",\n              \"-File\",\n              \"${CLAUDE_PROJECT_DIR}/.claude/hooks/block-rm.ps1\"\n            ]\n          }\n        ]\n      }\n    ]\n  }\n}\n```\n- Event names listed in the table include: PreToolUse, PostToolUse, PostToolUseFailure, PermissionRequest, PermissionDenied, UserPromptSubmit, Stop, SubagentStop, SessionStart, SessionEnd, Notification, PreCompact, and others.\n- Hook locations: `~/.claude/settings.json`, `.claude/settings.json` (shareable), `.claude/settings.local.json`, managed policy, plugin `hooks/hooks.json`.\n\n**2. Stdin JSON for PreToolUse (verbatim example, Bash)**\n```json\n{\n  \"session_id\": \"abc123\",\n  \"prompt_id\": \"<id>\",\n  \"transcript_path\": \"~/.claude/projects/.../transcript.jsonl\",
... [4310 more characters not shown]
````

**Result:**

```
{"success":true,"message":"Report delivered to your caller."}
```
