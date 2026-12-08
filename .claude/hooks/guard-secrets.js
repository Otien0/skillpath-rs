// PreToolUse (Write|Edit|MultiEdit): refuse to write secrets or a real .env file.
const input = JSON.parse(require("fs").readFileSync(0, "utf8"));
const t = input.tool_input ?? {};
const file = String(t.file_path ?? "").replace(/\\/g, "/");
const text = [t.content, t.new_string, ...(t.edits ?? []).map((e) => e.new_string)]
  .filter(Boolean)
  .join("\n");

const block = (why) => {
  process.stderr.write(`Blocked by guard-secrets: ${why}. Secrets come only from the environment.`);
  process.exit(2);
};

if (/(^|\/)\.env(\.(local|production|development))?$/.test(file)) block("writing a real .env file");

const secrets = [
  [/sk-ant-[A-Za-z0-9_-]{20,}/, "an Anthropic API key"],
  [/\b[A-Z][A-Z0-9_]*(API_KEY|TOKEN|SECRET|PASSWORD)[ \t]*[=:][ \t]*["']?[A-Za-z0-9_\-./+]{12,}/, "a credential assignment"],
  [/-----BEGIN [A-Z ]*PRIVATE KEY-----/, "a private key"],
  [/\b(ghp|gho|github_pat)_[A-Za-z0-9_]{20,}/, "a GitHub token"],
  [/\bAKIA[0-9A-Z]{16}\b/, "an AWS access key"],
];
for (const [pattern, what] of secrets) if (pattern.test(text)) block(`content looks like ${what}`);
