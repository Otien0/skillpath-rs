// PostToolUse (Edit|Write|MultiEdit): flag em/en dashes in any edited file, and .rs files whose
// non-test code exceeds 400 lines. Problems go back to Claude via exit 2 + stderr.
const fs = require("fs");

const MAX_RS_LINES = 400;
const input = JSON.parse(fs.readFileSync(0, "utf8"));
const file = String(input.tool_input?.file_path ?? "");
let text;
try {
  text = fs.readFileSync(file, "utf8");
} catch {
  process.exit(0); // deleted or unreadable: nothing to check
}

const lines = text.split("\n");
const problems = [];

lines.forEach((line, i) => {
  if (/[\u2013\u2014]/.test(line)) {
    problems.push(`line ${i + 1}: em/en dash; write "1 to 5" or use a colon, comma or parentheses`);
  }
});

if (file.endsWith(".rs")) {
  // Code lines = everything before the test module (kept at the end of the file).
  const testStart = lines.findIndex((l) => /^\s*#\[cfg\(test\)\]/.test(l));
  const codeLines = testStart === -1 ? lines.length : testStart;
  if (codeLines > MAX_RS_LINES) {
    problems.push(`${codeLines} lines of non-test code (max ${MAX_RS_LINES}): split into a module folder`);
  }
}

if (problems.length) {
  process.stderr.write(`style-check: ${file}\n${problems.slice(0, 15).join("\n")}`);
  process.exitCode = 2;
}
