"""Export this repo's Claude Code sessions as readable Markdown, scrubbed for publishing.

Usage (from the repo root):

    python scripts/export_sessions.py [SOURCE_DIR] [OUT_DIR]

SOURCE_DIR defaults to this repo's folder under ~/.claude/projects, OUT_DIR to
agent-logs. The output keeps the work: the user's messages, the agent's replies, every
tool call and its result (long ones truncated), hook blocks and context summaries.

It drops every metadata record (account, organization, credential, cost, request
routing, IDE state), images and hidden reasoning. In the text it keeps, it replaces API
keys, home directory paths, email addresses, UUIDs, request and message ids, dates and
clock times, and turns em and en dashes into plain ones (the repo's writing rules).
"""

import json
import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
HOME = Path.home()
TRUNCATE = 3000

MONTH = r"(?:Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec)[a-z]*"
FILE_EXTENSIONS = {"md", "rs", "json", "toml", "py", "js", "ts", "txt", "sql", "yml", "yaml", "lock"}
EM_DASH, EN_DASH = chr(0x2014), chr(0x2013)


def project_slug(path: Path) -> str:
    """Claude Code's folder name for a project: the path with separators as hyphens."""
    return re.sub(r"[:\\/]", "-", str(path))


def scrubbers():
    """The replacements, in order. Keys go first, so no later rule can split one."""
    user = re.escape(HOME.name)
    sep = r"(?:\\\\|\\|/)+"
    email = re.compile(r"[A-Za-z0-9._%+-]+@([A-Za-z0-9-]+\.)+([A-Za-z]{2,})")

    def mask_email(match):
        tld = match.group(2).lower()
        return match.group(0) if tld in FILE_EXTENSIONS else "<email>"

    return [
        (re.compile(r"sk-ant-[A-Za-z0-9_-]{8,}"), "<redacted-api-key>"),
        (re.compile(r"\b(?:ghp|gho|github_pat)_[A-Za-z0-9_]{16,}"), "<redacted-token>"),
        (re.compile(r"(?i)[a-z]--Users-" + user + r"[A-Za-z0-9_-]*"), "<project-folder>"),
        (re.compile(r"(?i)(?:\b[a-z]:|/[a-z](?=/))" + sep + "Users" + sep + user + r"\b"), "~"),
        (re.compile(r"(?i)/home/" + user + r"\b"), "~"),
        (email, mask_email),
        (re.compile(r"\b[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}\b"), "<id>"),
        (re.compile(r"\b(?:req|msg|toolu)_[A-Za-z0-9]{10,}"), "<id>"),
        (re.compile(r"\b\d{4}-\d{2}-\d{2}[T ]\d{2}:\d{2}(?::\d{2}(?:\.\d+)?)?Z?"), "<time>"),
        (re.compile(r"\b(?:19|20)\d{2}-\d{2}-\d{2}\b"), "<date>"),
        (re.compile(r"\b(?:Mon|Tue|Wed|Thu|Fri|Sat|Sun)[a-z]* " + MONTH + r" \d{1,2} \d{2}:\d{2}:\d{2} \d{4}"), "<time>"),
        (re.compile(r"\b" + MONTH + r" \d{1,2},? (?:19|20)\d{2}\b"), "<date>"),
        (re.compile(r"\b\d{1,2} " + MONTH + r",? (?:19|20)\d{2}\b"), "<date>"),
        (re.compile(r"\b\d{1,2}:\d{2}(?::\d{2})?\s?(?:[AaPp][Mm])\b"), "<time>"),
        (re.compile(r"\b\d{2}:\d{2}:\d{2}\b"), "<time>"),
        (re.compile(EM_DASH), "--"),
        (re.compile(EN_DASH), "-"),
    ]


SCRUBBERS = scrubbers()
REMINDER = re.compile(r"<system-reminder>.*?</system-reminder>", re.S)


def scrub(text: str) -> str:
    for pattern, replacement in SCRUBBERS:
        text = pattern.sub(replacement, text)
    return text


def clip(text: str, limit: int = TRUNCATE) -> str:
    if len(text) <= limit:
        return text
    return text[:limit] + f"\n... [{len(text) - limit} more characters not shown]"


def fence(text: str) -> str:
    """A code block that the text itself can't close."""
    ticks = "```"
    while ticks in text:
        ticks += "`"
    return f"{ticks}\n{text}\n{ticks}"


def as_text(content) -> str:
    """The text of a tool result or message content, whatever its shape."""
    if isinstance(content, str):
        return content
    if isinstance(content, list):
        parts = []
        for block in content:
            if isinstance(block, dict) and block.get("type") == "text":
                parts.append(block.get("text", ""))
            elif isinstance(block, dict) and block.get("type") == "image":
                parts.append("[image not exported]")
        return "\n".join(parts)
    return json.dumps(content, ensure_ascii=False)


def user_entry(record) -> list:
    content = record["message"]["content"]
    if record.get("isCompactSummary"):
        return ["### Context summary (written when the conversation was compacted)", clip(as_text(content), 6000)]
    if record.get("isMeta"):
        return []
    if isinstance(content, str):
        content = [{"type": "text", "text": content}]
    out = []
    for block in content:
        kind = block.get("type")
        if kind == "text":
            text = REMINDER.sub("", block.get("text", "")).strip()
            if text and not text.startswith("<task-notification>"):
                out += ["### User", text]
        elif kind == "image":
            out += ["### User", "[image not exported]"]
        elif kind == "tool_result":
            label = "Tool error" if block.get("is_error") else "Result"
            text = REMINDER.sub("", as_text(block.get("content", ""))).strip()
            out += [f"**{label}:**", fence(clip(text or "(empty)"))]
    return out


def assistant_entry(record) -> list:
    out = []
    for block in record["message"]["content"]:
        kind = block.get("type")
        if kind == "text" and block.get("text", "").strip():
            out += ["### Agent", block["text"].strip()]
        elif kind == "tool_use":
            arguments = json.dumps(block.get("input", {}), indent=2, ensure_ascii=False)
            out += [f"**Tool call: `{block.get('name')}`**", fence(clip(arguments))]
    return out


def attachment_entry(record) -> list:
    attachment = record.get("attachment", {})
    kind = attachment.get("type")
    if kind == "queued_command" and attachment.get("commandMode") == "prompt":
        text = REMINDER.sub("", as_text(attachment.get("prompt", ""))).strip()
        return ["### User (sent while the agent was working)", text] if text else []
    if kind == "hook_blocking_error":
        detail = attachment.get("blockingError", {})
        message = detail.get("blockingError") if isinstance(detail, dict) else detail
        return [f"**Hook blocked ({attachment.get('hookName')}):**", fence(clip(str(message)))]
    return []


def export(transcript: Path, title: str, main_session: bool) -> str:
    """`transcript` as Markdown. In a main session, side branches are skipped; in a
    subagent's own transcript every record is one, so all are kept."""
    lines = [f"# {title}", ""]
    for raw in transcript.read_text(encoding="utf-8").splitlines():
        record = json.loads(raw)
        if main_session and record.get("isSidechain"):
            continue
        kind = record.get("type")
        if kind == "user":
            entry = user_entry(record)
        elif kind == "assistant":
            entry = assistant_entry(record)
        elif kind == "attachment":
            entry = attachment_entry(record)
        else:
            entry = []
        for part in entry:
            lines += [part, ""]
    return scrub("\n".join(lines))


def main() -> None:
    source = Path(sys.argv[1]) if len(sys.argv) > 1 else HOME / ".claude" / "projects" / project_slug(REPO)
    out = Path(sys.argv[2]) if len(sys.argv) > 2 else REPO / "agent-logs"
    sessions = sorted(source.glob("*.jsonl"), key=lambda p: p.stat().st_mtime)
    if not sessions:
        sys.exit(f"no session transcripts in {source}")
    (out / "subagents").mkdir(parents=True, exist_ok=True)
    written = []
    for number, transcript in enumerate(sessions, 1):
        name = f"session-{number}.md"
        (out / name).write_text(export(transcript, f"Session {number}", main_session=True), encoding="utf-8")
        written.append(name)
        agents = sorted((source / transcript.stem / "subagents").glob("*.jsonl"), key=lambda p: p.stat().st_mtime)
        for index, agent in enumerate(agents, 1):
            meta_path = agent.with_suffix(".meta.json")
            meta = json.loads(meta_path.read_text(encoding="utf-8")) if meta_path.exists() else {}
            kind = meta.get("agentType", "agent")
            title = f"Session {number}, subagent {index}: {kind}: {meta.get('description', '')}".rstrip(": ")
            agent_name = f"subagents/session-{number}-{index:02d}-{kind}.md"
            (out / agent_name).write_text(export(agent, title, main_session=False), encoding="utf-8")
            written.append(agent_name)
    for name in written:
        print(f"{out.name}/{name}")


if __name__ == "__main__":
    main()
