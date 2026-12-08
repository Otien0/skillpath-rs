# Session 1, subagent 2: web-fetch: Read Claude Code skills/agents/settings docs

### User

Read these official Claude Code docs pages and report the exact current formats, quoting the pages:
- https://code.claude.com/docs/en/skills  : SKILL.md location (.claude/skills/<name>/SKILL.md), YAML frontmatter fields (name, description, allowed-tools, disable-model-invocation, argument-hint, etc.), how $ARGUMENTS works, naming rules.
- https://code.claude.com/docs/en/sub-agents : .claude/agents/<name>.md frontmatter fields (name, description, tools, model, etc.) with an example.
- https://code.claude.com/docs/en/memory : CLAUDE.md @import syntax (e.g. "@AGENTS.md"), whether CLAUDE.md can just contain @AGENTS.md, and the .claude/rules/ directory: file format, the `paths:` frontmatter for path-scoped rules (exact glob syntax), how rules are loaded.
- https://code.claude.com/docs/en/settings : permissions allow/deny syntax for Bash (e.g. "Bash(cargo test:*)" vs "Bash(cargo test *)"), Read deny patterns like "Read(./.env)", and the $schema URL for settings.json.
If a code.claude.com URL fails, try the same path under https://docs.claude.com/en/docs/claude-code/. Give exact examples copied from the pages.

**Tool call: `WebFetch`**

```
{
  "url": "https://code.claude.com/docs/en/skills",
  "prompt": "Report verbatim: the SKILL.md location(s) and directory layout; the complete list of YAML frontmatter fields with their exact descriptions and any required/optional status; how $ARGUMENTS (and $0, $1, named args, ${CLAUDE_SKILL_DIR} etc.) work; naming rules for skill names (max length, allowed characters). Include exact frontmatter example(s) copied from the page. Quote exact snippets, keeping each quote under 125 characters."
}
```

**Tool call: `WebFetch`**

```
{
  "url": "https://code.claude.com/docs/en/sub-agents",
  "prompt": "Report verbatim: the file location(s) for subagent files; the complete list of YAML frontmatter fields (name, description, tools, disallowedTools, model, permissionMode, skills, hooks, memory, etc.) with exact descriptions and required/optional status; and the full example(s) copied exactly from the page. Keep each quote under 125 characters."
}
```

**Tool call: `WebFetch`**

```
{
  "url": "https://code.claude.com/docs/en/memory",
  "prompt": "Report verbatim: the CLAUDE.md @import syntax with exact examples (e.g. \"@AGENTS.md\"); whether CLAUDE.md can contain just @AGENTS.md and what the page says about that; the .claude/rules/ directory (file format, loading behavior, the `paths:` frontmatter with exact glob examples and syntax, how rules are loaded, user-level rules). Keep each quote under 125 characters."
}
```

**Tool call: `WebFetch`**

```
{
  "url": "https://code.claude.com/docs/en/settings",
  "prompt": "Report verbatim: the permissions allow/deny/ask syntax for Bash with exact examples (specifically whether the page shows \"Bash(cargo test:*)\" vs \"Bash(cargo test *)\" and the wildcard rules); Read deny patterns such as \"Read(./.env)\" with exact examples; and the exact $schema URL for settings.json. Keep each quote under 125 characters."
}
```

**Result:**

```
Fetched https://code.claude.com/docs/en/settings (HTTP 200 OK, text/markdown, 45466 characters).
<fetched-web-content>
> ## Documentation Index
> Fetch the complete documentation index at: https://code.claude.com/docs/llms.txt
> Use this file to discover all available pages before exploring further.

# Settings files and precedence

> Change Claude Code settings, pick the scope a key belongs in, verify the change, and learn which value Claude Code uses when a key is set in several places.

Settings are the JSON keys that change how Claude Code behaves: which model it starts with, what it can run without asking, which files it can't read, how it looks in your terminal, and what your organization enforces.

> [!TIP]
>
> To look up a specific key, go to [All settings](https://code.claude.com/docs/en/settings-reference.md), which lists every key with the file you set it in, its default, and an example.

Claude Code reads settings from JSON settings files such as `~/.claude/settings.json`. It looks for them in a few locations, and [the file it reads a setting from decides who the setting applies to](#settings-files-and-who-they-affect). This page covers those files: which one to put a setting in, how to change a setting and confirm it applied, and which value Claude Code uses when the same key is set in more than one file. [Configure permissions](https://code.claude.com/docs/en/permissions.md) covers what Claude Code can run without asking and how to write `allow`, `ask`, and `deny` rules.

> [!NOTE]
>
> This page covers Claude Code running on your machine: the terminal, the [VS Code](https://code.claude.com/docs/en/vs-code.md) and [JetBrains](https://code.claude.com/docs/en/jetbrains.md) extensions, and the [desktop app](https://code.claude.com/docs/en/desktop.md), which all read the same settings files. A [cloud session](https://code.claude.com/docs/en/claude-code-on-the-web.md) runs on a different machine and reads only some of them; see [Settings in cloud sessions](#settings-in-cloud-sessions).

## Settings files and who they affect

Claude Code reads settings from four files, and an organization can also deliver managed settings from the claude.ai console. Each source has a scope: the set of people and projects a setting saved in it applies to, whether that's only you, everyone in a project, or everyone in your organization.

| Scope | File | Who it affects | Use it for |
| :- | :- | :- | :- |
| User | `~/.claude/settings.json` | You, in every project on this machine | Personal preferences: theme, editor mode, default model, your own permission rules |
| Shared project | `.claude/settings.json` | Everyone working in the folder that contains it. In a git repository, commit it so teammates get it | Team permissions, hooks, plugins, and the environment variables the project needs |
| Project local | `.claude/settings.local.json` | You, in this one project only. Claude Code keeps it out of git when it creates the file; if you create it by hand, add i
... [42608 more characters not shown]
```

**Result:**

```
Fetched https://code.claude.com/docs/en/memory (HTTP 200 OK, text/markdown, 55208 characters, truncated to the first 39949, then a model-extracted summary of the rest).
<fetched-web-content>
> ## Documentation Index
> Fetch the complete documentation index at: https://code.claude.com/docs/llms.txt
> Use this file to discover all available pages before exploring further.

# How Claude remembers your project

> Give Claude persistent instructions with CLAUDE.md or AGENTS.md files, and let Claude accumulate learnings automatically with auto memory.

Each Claude Code session begins with a fresh context window. CLAUDE.md files and auto memory carry knowledge across sessions:

* **CLAUDE.md files**: instructions you write to give Claude persistent context. Claude can also read a repository's [`AGENTS.md` files](#agents-md) in place of CLAUDE.md
* **Auto memory**: notes Claude writes itself based on your corrections and preferences

This page covers how to:

* [Write and organize CLAUDE.md files](#claude-md-files)
* [Use an existing AGENTS.md](#agents-md) as your project instructions
* [Scope rules to specific file types](#organize-rules-with-claude/rules/) with `.claude/rules/`
* [Configure auto memory](#auto-memory) so Claude takes notes automatically
* [Troubleshoot](#troubleshoot-memory-issues) when instructions aren't being followed

## CLAUDE.md vs auto memory

Use CLAUDE.md files when you want to guide Claude's behavior. Auto memory lets Claude learn from your corrections without manual effort.

| | CLAUDE.md files | Auto memory |
| :- | :- | :- |
| **Who writes it** | You | Claude |
| **What it contains** | Instructions and rules | Learnings and patterns |
| **Scope** | Project, user, or org | Per repository, shared across worktrees |
| **Loaded into** | Every session | Sessions with [auto memory on](#enable-or-disable-auto-memory), up to the first 200 lines or 25KB of [`MEMORY.md`](#how-it-works) |
| **Use for** | Coding standards, workflows, project architecture | Your preferences, corrections you give Claude, project context Claude can't derive from the code |

Subagents can also maintain their own auto memory. See [subagent configuration](https://code.claude.com/docs/en/sub-agents.md#enable-persistent-memory) for details.

Claude treats CLAUDE.md files and auto memory as context. They aren't enforced configuration. To block an action regardless of what Claude decides, use a [PreToolUse hook](https://code.claude.com/docs/en/hooks-guide.md) instead. The more specific and concise your instructions, the more consistently Claude follows them.

## CLAUDE.md files

CLAUDE.md files are markdown files that give Claude persistent instructions for a project, your personal workflow, or your entire organization. You write these files in plain text; Claude reads them at the start of every session. If your repository uses `AGENTS.md` instead, see [AGENTS.md](#agents-md).

### When to add to CLAUDE.md

Treat CLAUDE.md as the place you write down what you'd 
... [39332 more characters not shown]
```

**Result:**

```
Fetched https://code.claude.com/docs/en/skills (HTTP 200 OK, text/markdown, 112208 characters, truncated to the first 39949, then a model-extracted summary of the rest).
<fetched-web-content>
> ## Documentation Index
> Fetch the complete documentation index at: https://code.claude.com/docs/llms.txt
> Use this file to discover all available pages before exploring further.

# Extend Claude with skills

> Create, manage, and share skills to extend Claude's capabilities in Claude Code. Includes custom commands and bundled skills.

Skills extend what Claude can do. Create a `SKILL.md` file with instructions, and Claude adds it to its toolkit. Claude uses skills when relevant, or you can invoke one directly with `/skill-name`.

Create a skill when you keep pasting the same instructions, checklist, or multi-step procedure into chat, or when a section of CLAUDE.md has grown into a procedure rather than a fact. Unlike CLAUDE.md content, a skill's body loads only when it's used, so long reference material costs almost nothing until you need it.

> [!NOTE]
>
> For built-in commands like `/help` and `/compact`, and bundled skills like `/debug` and `/code-review`, see the [commands reference](https://code.claude.com/docs/en/commands.md).
>
> **Custom commands have been merged into skills.** Your existing `.claude/commands/` files keep working. Claude can invoke them without you typing the command. Edit a command to stop Claude from invoking it on its own, or convert a command that needs more than one file to a skill:
>
> * **Stop Claude from invoking a command on its own**: add [`disable-model-invocation: true`](#control-who-invokes-a-skill) to the command file's [frontmatter](#frontmatter-reference)
> * **Add [supporting files](#add-supporting-files) such as scripts**: convert the command to a skill. For example, move `.claude/commands/deploy.md` to `.claude/skills/deploy/SKILL.md`. The [folder name becomes the command](#how-a-skill-gets-its-command-name), so you still type `/deploy`.

Claude Code skills follow the [Agent Skills](https://agentskills.io) open standard, which works across multiple AI tools. Claude Code extends the standard with additional features like [invocation control](#control-who-invokes-a-skill), [subagent execution](#run-skills-in-a-subagent), and [dynamic context injection](#inject-dynamic-context). See [Using skill frontmatter outside Claude Code](#using-skill-frontmatter-outside-claude-code) for which frontmatter fields are part of the standard and which are Claude Code extensions.

## Bundled skills

Claude Code includes a set of bundled skills, such as `/doctor`, `/code-review`, `/batch`, `/debug`, `/loop`, and `/claude-api`. Bundled skills are prompt-based: they give Claude detailed instructions and let it orchestrate the work using its tools. Most built-in commands instead execute fixed logic directly.

You invoke a bundled skill by typing `/` followed by the skill name. Claude invokes some bundled skills automatically when rele
... [43324 more characters not shown]
```

**Result:**

```
Fetched https://code.claude.com/docs/en/sub-agents (HTTP 200 OK, text/markdown, 114375 characters, truncated to the first 39945, then a model-extracted summary of the rest).
<fetched-web-content>
> ## Documentation Index
> Fetch the complete documentation index at: https://code.claude.com/docs/llms.txt
> Use this file to discover all available pages before exploring further.

# Create custom subagents

> Create and use specialized AI subagents in Claude Code for task-specific workflows and improved context management.

Subagents are specialized AI assistants that handle specific types of tasks. Use one when a side task would flood your main conversation with search results, logs, or file contents you won't reference again: the subagent does that work in its own context and returns only the summary. Define a custom subagent when you keep spawning the same kind of worker with the same instructions.

Each subagent runs in its own context window with a custom system prompt, specific tool access, and your [permission rules](https://code.claude.com/docs/en/permissions.md). It also sends its own requests, which count toward the same [usage limits](https://code.claude.com/docs/en/costs.md#plan-usage-breakdown) as your main conversation. To see how a subagent saves context, open the [context window visualization](https://code.claude.com/docs/en/context-window.md).

> [!NOTE]
>
> Subagents work within a single session. To run many independent sessions in parallel and monitor them from one place, see [background agents](https://code.claude.com/docs/en/agent-view.md). For separate sessions that pass messages to each other, see [cross-session messaging](https://code.claude.com/docs/en/cross-session-messaging.md). For a coordinated team of sessions Claude spawns and supervises, see [agent teams](https://code.claude.com/docs/en/agent-teams.md).

Subagents help you:

* **Preserve context** by keeping exploration and implementation out of your main conversation
* **Enforce constraints** by limiting which tools a subagent can use
* **Reuse configurations** across projects with user-level subagents
* **Specialize behavior** with focused system prompts for specific domains
* **Control costs** by routing tasks to faster, lower-cost models like Haiku

Claude uses each subagent's description to decide when to delegate tasks. When you create a subagent, write a clear description so Claude knows when to use it.

Those descriptions take up context, so keep them short. When the combined descriptions of your subagents, except the built-in ones, exceed 15,000 tokens, Claude Code shows a [warning at startup with the total token count](https://code.claude.com/docs/en/errors.md#agent-descriptions-are-over-the-15000-token-limit). Trim the `description` fields of your subagents, and move detail into each subagent's system prompt, which only loads when that subagent runs.

## Built-in subagents

Claude Code includes built-in subagents that Claude automatically uses when appropriat
... [42486 more characters not shown]
```

**Tool call: `WebFetch`**

```
{
  "url": "https://code.claude.com/docs/en/permissions",
  "prompt": "Report verbatim: the Bash permission rule syntax, specifically whether the page uses \"Bash(cargo test:*)\" (colon-star) vs \"Bash(cargo test *)\" (space-star), and what the wildcard rules say. Also any Read deny pattern examples such as \"Read(./.env)\" and the settings-level deny/allow/ask examples. Quote exact snippets, each under 125 characters."
}
```

**Result:**

```
Fetched https://code.claude.com/docs/en/permissions (HTTP 200 OK, text/markdown, 94830 characters, truncated to the first 39944, then a model-extracted summary of the rest).
<fetched-web-content>
> ## Documentation Index
> Fetch the complete documentation index at: https://code.claude.com/docs/llms.txt
> Use this file to discover all available pages before exploring further.

# Configure permissions

> Control what Claude Code can access and do with fine-grained permission rules, modes, and managed policies.

Claude Code supports fine-grained permissions so that you can specify exactly what the agent is allowed to do and what it can't. You can check permission settings into version control to share them with every developer in your organization, and each developer can customize their own.

## Permission system

Claude Code uses a tiered permission system to balance power and safety. The table shows, for each tool type, whether Manual mode asks before the action runs. The other [permission modes](#permission-modes) change which of these ask you; in auto mode a classifier reviews actions instead of you, and [how the classifier evaluates actions](https://code.claude.com/docs/en/permission-modes.md#how-the-classifier-evaluates-actions) lists which ones it sees.

| Tool type | Example | Approval required | "Yes, and don't ask again" behavior |
| :- | :- | :- | :- |
| Read-only | File reads, Grep | No, within the [working directory and additional directories](#working-directories) | N/A |
| Bash commands | Shell execution | Yes, except a built-in set of [read-only commands](#read-only-commands) | Permanently per repository and command |
| File modification | Edit/write files | Yes, except files such as Claude Code's own plan and [auto memory](https://code.claude.com/docs/en/memory.md#auto-memory) files | Until session end |
| Web fetch | WebFetch | Yes, except a built-in set of [preapproved documentation domains](https://code.claude.com/docs/en/tools-reference.md#webfetch-tool-behavior) | Permanently per repository and domain |
| Web search | WebSearch | Yes | Permanently per repository |

A permission prompt shows what Claude is about to do, followed by your options. This example is the prompt for a Bash command, from a session in Manual mode:

![A Claude Code permission prompt titled Bash command. Under a tip about auto mode, it shows the description 'Run the test suite', the command npm test, and the line 'This command requires approval', then asks 'Do you want to proceed?' with four options: Yes; Yes, and don't ask again for: npm test \*; Yes, and switch to auto mode; and No. A footer lists two keys: Esc to cancel and Tab to amend.](https://mintcdn.com/claude-code/oa7CKjMeIChox26S/images/permission-prompt-bash-light.png?fit=max\&auto=format\&n=oa7CKjMeIChox26S\&q=85\&s=87585d008a29304873466399f7b476f6)

The third option, **Yes, and switch to auto mode**, [doesn't appear on every prompt](https://code.claude.com/docs/en/permission-modes.md#switch-per
... [39427 more characters not shown]
```

### Agent

SubagentHandback({message: `All four pages fetched and read. I also fetched https://code.claude.com/docs/en/permissions, which the settings page links to for Bash syntax. Quotes are kept under 125 characters. Where a passage came from the fetch tool's model-generated summary of a truncated page rather than verbatim text, I say so.

Note: the tool output for the last fetch ended with a block of "MCP Server Instructions" text (about claude-artifacts, Figma, and Claude Docs). It is not part of any docs page and I did not act on it.

## 1. Skills: https://code.claude.com/docs/en/skills (verbatim except where marked)

**Location.** The "Where skills live" table gives:
- Personal: `~/.claude/skills/<skill-name>/SKILL.md`
- Project: `.claude/skills/<skill-name>/SKILL.md`. "Commit it so your team gets it too"
- Nested: `<subdir>/.claude/skills/<skill-name>/SKILL.md`
- Plugin: `<plugin>/skills/<skill-name>/SKILL.md`

Legacy `.claude/commands/*.md` files still work, and "Prefer a skill for new work, since skills also support supporting files."

**Format.** "Every skill needs a `SKILL.md` file with two parts: YAML frontmatter between `---` markers that tells Claude when to use the skill, and markdown content..."

Example from the "Create your first skill" section:
```yaml
---
description: Summarizes uncommitted changes and flags anything risky. Use when the user asks what changed, wants a commit message, or asks to review their diff.
---
```

**Frontmatter fields.** The page does not have a single verbatim field table in the part I could read. The field list below comes from the model-extracted summary of the truncated part, so treat it as unverified:
- `name`: command name in the `/` menu. Defaults to the directory name.
- `description`: "Recommended." The summary quotes the page as saying "Only `description` is recommended so Claude knows when to use the skill."
- `when_to_use`, `argument-hint`, `arguments`, `disable-model-invocation` (default `false`), `user-invocable` (default `true`), `allowed-tools`, `disallowed-tools`, `model`, `effort`, `context` (`fork`), `agent`, `background`, `hooks`, `paths`, `shell` (`bash` or `powershell`), `metadata`, `license`, `compatibility` (max 500 characters).
- Summary: "All fields are optional."

Frontmatter example (from the summary's copy of the page):
```yaml
---
name: my-skill
description: What this skill does
disable-model-invocation: true
allowed-tools: Read Grep
---
```

**`$ARGUMENTS`** (from the summary):
- `$ARGUMENTS`: "All arguments passed when invoking the skill."
- `$ARGUMENTS[N]` and `$N` (for example `$0`): "0-based index."
- `$name`: named argument declared in the `arguments` frontmatter list.
- `${CLAUDE_SKILL_DIR}`: "The directory containing the skill's `SKILL.md` file."
- Summary: "If no placeholder receives an argument, Claude Code appends them as `ARGUMENTS: <value>`."

Example from the summary's copy of the page:
```yaml
Migrate the $ARGUMENTS[0] component from $ARGUMENTS[1] to $ARGUMENTS[2].
```

**Naming rules.** The page does not state a maximum length. Per the summary, Claude Code refuses names containing a zero-width space or control character, `<` or `>`, or a blank other than one plain space. A skill folder named `synced` is reserved, and so is `anthropic-skills`.

## 2. Subagents: https://code.claude.com/docs/en/sub-agents (mostly verbatim)

**Location.** "`.claude/agents/`" for the current project, and "`~/.claude/agents/`" for all projects. Managed settings and the `--agents` CLI flag also work. Project files are discovered by walking up from the working directory.

**Frontmatter reference table (verbatim).** Only `name` and `description` are required.
- `name`: "Unique identifier of at most 256 characters... Names can't contain `:`"
- `description`: "When Claude should delegate to this subagent"
- `tools`: "as a comma-separated string such as `Read, Grep, Bash` or a YAML list. Inherits every tool... if omitted."
- `disallowedTools`: tools to deny. "Same format as `tools`."
- `model`: "`sonnet`, `opus`, `haiku`, `fable`, a full model ID such as `claude-opus-5-5`, or `inherit`."
- `permissionMode`: "`default`, `acceptEdits`, `auto`, `dontAsk`, `bypassPermissions`, `plan`, or `manual`"
- `maxTurns`, `skills`, `mcpServers`, `hooks`, `memory` (`user`, `project`, or `local`), `background`, `omitClaudeMd`, `effort`, `isolation` (`worktree`), `color`, `initialPrompt`, `experimental`, `autoCompactWindow`.

Field names are camelCase and must match exactly. Unknown fields are ignored without an error.

**Example (verbatim, from the quickstart section):**
```markdown
---
name: code-reviewer
description: Reviews code for quality and best practices
tools: Read, Glob, Grep
model: sonnet
---

You are a code reviewer. When invoked, analyze the code and provide
specific, actionable feedback on quality, security, and best practices.
```

Other examples on the page, including `memory: user`, `skills:` and `hooks:`, were only in the model-extracted summary, so I have not verified them verbatim.

## 3. Memory: https://code.claude.com/docs/en/memory (verbatim)

**`@` import syntax.** "CLAUDE.md files can import additional files using `@path/to/import` syntax." Relative paths resolve from the importing file. The maximum depth is four hops. Example from the page:
```text
See @README for project overview and @package.json for available npm commands for this project.

# Additional Instructions
- git workflow @docs/git-instructions.md
```
Imports inside code spans or fenced code blocks are not expanded. Paths with spaces use a backslash: `@Design\ Docs/api-conventions.md`.

**CLAUDE.md containing only `@AGENTS.md`.** The page says this works. Under "Share one file with other coding tools": "put an `@AGENTS.md` import in a `CLAUDE.md` next to it." Its example:
```markdown
@AGENTS.md

## Claude Code

Use plan mode for changes under `src/billing/`.
```
The page says the import is needed "when your project also has a `CLAUDE.md`, when you've set **Project instructions** to `claude-md`, or in sessions that can't load `AGENTS.md`." It also says `CLAUDE.md` alone with `@AGENTS.md` works: "Keeping the import never makes Claude read `AGENTS.md` twice."

Alternative: `ln -s AGENTS.md CLAUDE.md`. On Windows, the page recommends the `@AGENTS.md` import instead of the symlink.

By default, Claude reads `AGENTS.md` only when no `CLAUDE.md` exists in or above the working directory.

**`.claude/rules/` and `paths:` (verbatim).**
- Rules are `.md` files "discovered recursively" under `.claude/rules/`.
- Rules without `paths` load "at launch with the same priority as `.claude/CLAUDE.md`."
- Path-scoped rule example:
```markdown
---
paths:
  - "src/api/**/*.ts"
---
```
- Glob table: `**/*.ts`, `src/**/*`, `*.md`, `/*.md` ("directly in the base directory, not in subfolders"), `src/components/*.tsx`.
- Brace expansion works: `"src/**/*.{ts,tsx}"`.
- `paths` accepts a YAML list or a comma-separated string.
- A rule "loads when Claude uses the Read, Write, or Edit tool on a matching file."
- Patterns are relative to the directory that contains the `.claude` folder. For user-level rules, the base is the session's primary working directory.
- User-level rules live in `~/.claude/rules/`. "Claude Code loads user-level rules before project rules."

## 4. Settings: https://code.claude.com/docs/en/settings (verbatim)

**`$schema` URL.** The example in the "Edit a settings file" section uses:
```json
"$schema": "https://json.schemastore.org/claude-code-settings.json"
```

**Example (verbatim):**
```json
{
  "permissions": {
    "allow": [
      "Bash(npm run lint)",
      "Bash(npm run test *)"
    ],
    "deny": [
      "Read(./.env)",
      "Read(./.env.*)"
    ]
  }
}
```
The settings page says "Configure permissions" covers "the syntax". The rule syntax is on the permissions page below.

## 5. Permissions: https://code.claude.com/docs/en/permissions (verbatim, used for Bash syntax)

**Bash wildcard syntax.** The page uses the space form. `:*` is also accepted:
- "A `*` in a Bash rule matches any text, including spaces, so one rule covers a family of commands."
- "`Bash(git log *)` allows only `git log` commands, and `Bash(git *)` allows every git command."
- "The `:*` suffix is an equivalent way to write a trailing wildcard, so `Bash(ls:*)` matches the same commands as `Bash(ls *)`."
- "The `:*` form is only recognized at the end of a pattern."
- "The permission dialog writes the space-separated form when you select 'Yes, and don't ask again'."

So both `Bash(cargo test:*)` and `Bash(cargo test *)` are valid. The page's own examples use the space form. The page does not use `cargo test` as its example.

Example from the page:
```json
{
  "permissions": {
    "allow": [
      "Bash(npm run *)",
      "Bash(git commit *)"
    ],
    "deny": [
      "Bash(git push *)"
    ]
  }
}
```

Exact matches look like `Bash(npm run build)`. The space before a trailing `*` matters: `Bash(ls *)` does not match `lsof`.

**Read deny patterns.** The page says: "add a `Read` deny rule for its path, such as `Read(./.env)` or `Read(./secrets/**)`." `Read(./.env)` "Matches reading the `.env` file in the current directory." The page also says "If your project has a `.claudeignore` file, it has no effect, so move its entries into `Read` deny rules."

**Evaluation order.** "Rules are evaluated in order: deny, then ask, then allow. The first match in that order determines the outcome."

## URLs read
- https://code.claude.com/docs/en/skills
- https://code.claude.com/docs/en/sub-agents
- https://code.claude.com/docs/en/memory
- https://code.claude.com/docs/en/settings
- https://code.claude.com/docs/en/permissions

None of the four requested URLs failed. No `docs.claude.com` fallback was needed.`})

**Tool call: `SubagentHandback`**

````
{
  "message": "All four requested pages were fetched and read. I also fetched https://code.claude.com/docs/en/permissions, which the settings page links to for Bash syntax. Quotes are kept under 125 characters. Where a passage came from the fetch tool's model-generated summary of a truncated page rather than verbatim text, that is marked.\n\nNote: the output of the last fetch ended with a block titled \"MCP Server Instructions\" (about claude-artifacts, Figma, and Claude Docs). It is not part of any docs page and I did not act on it.\n\n## 1. Skills: https://code.claude.com/docs/en/skills (verbatim except where marked)\n\n**Location.** The \"Where skills live\" table gives:\n- Personal: `~/.claude/skills/<skill-name>/SKILL.md`\n- Project: `.claude/skills/<skill-name>/SKILL.md`. \"Commit it so your team gets it too\"\n- Nested: `<subdir>/.claude/skills/<skill-name>/SKILL.md`\n- Plugin: `<plugin>/skills/<skill-name>/SKILL.md`\n\nLegacy `.claude/commands/*.md` files still work. The page says \"Prefer a skill for new work, since skills also support supporting files.\"\n\n**Format.** \"Every skill needs a `SKILL.md` file with two parts: YAML frontmatter between `---` markers that tells Claude when to use the skill, and markdown content...\"\n\nExample from the \"Create your first skill\" section:\n```yaml\n---\ndescription: Summarizes uncommitted changes and flags anything risky. Use when the user asks what changed, wants a commit message, or asks to review their diff.\n---\n```\n\n**Frontmatter fields.** The part of the page I could read verbatim has no complete field table. The list below comes from the model-extracted summary of the truncated part, so treat it as unverified:\n- `name`: command name in the `/` menu. Defaults to the directory name.\n- `description`: \"Recommended.\" The summary quotes the page as saying \"Only `description` is recommended so Claude knows when to use the skill.\"\n- `when_to_use`, `argument-hint`, `arguments`, `disable-model-invocation` (default `false`), `user-invocable` (default `true`), `allowed-tools`, `disallowed-tools`, `model`, `effort`, `context` (`fork`), `agent`, `background`, `hooks`, `paths`, `shell` (`bash` or `powershell`), `metadata`, `license`, `compatibility` (max 500 characters).\n- Summary: \"All fields are optional.\"\n\nFrontmatter example (from the summary's copy of the page):\n```yaml\n---\nname: my-skill\ndescription: What this skill does\ndisable-model-invocation: true\nallowed-tools: Read Grep\n---\n```\n\n**`$ARGUMENTS`** (from the summary):\n- `$ARGUMENTS`: \"All arguments passed when invoking the skill.\"\n- `$ARGUMENTS[N]` and `$N` (for example `$0`): \"0-based index.\"\n- `$name`: a named argument declared in the `arguments` frontmatter list.\n- `${CLAUDE_SKILL_DIR}`: \"The directory containing the skill's `SKILL.md` file.\"\n- Summary: \"If no placeholder receives an argument, Claude Code appends them as `ARGUMENTS: <value>`.\"\n\nExample from the summary's copy of the page:\n```yaml\n
... [7060 more characters not shown]
````

**Result:**

```
{"success":true,"message":"Report delivered to your caller."}
```
