// PreToolUse (Bash|PowerShell): block history rewrites and reads of real .env files.
// Exit 2 + stderr = blocked; the reason is shown to Claude.
const input = JSON.parse(require("fs").readFileSync(0, "utf8"));
const cmd = String(input.tool_input?.command ?? "");

const rules = [
  [/git\s+push\b[^\n]*(\s--force(-with-lease|-if-includes)?\b|\s-f\b|\s\+\S)/, "force-push rewrites shared history"],
  [/git\s+rebase\b/, "rebase rewrites history (the brief forbids it)"],
  [/git\s+reset\b[^\n]*--hard\b/, "reset --hard discards work"],
  [/git\s+(merge|commit)\b[^\n]*--squash\b/, "squashing removes the decision trail"],
  [/git\s+commit\b[^\n]*--amend\b/, "amend rewrites a commit; make a new one"],
  [/(^|[\s/\\'"=<])\.env(\.(local|production|development))?(?=$|[\s'";|&)>])/, "real .env files hold secrets; use .env.example"],
];

for (const [pattern, why] of rules) {
  if (pattern.test(cmd)) {
    process.stderr.write(`Blocked by guard-bash: ${why}.`);
    process.exit(2);
  }
}
