// PostToolUse (Edit|Write|MultiEdit): after a .rs edit, run `cargo fmt` and `cargo check`.
// Compile errors go back to Claude via exit 2 + stderr (the edit has already happened).
const { spawnSync } = require("child_process");
const os = require("os");
const path = require("path");

const input = JSON.parse(require("fs").readFileSync(0, "utf8"));
if (!String(input.tool_input?.file_path ?? "").endsWith(".rs")) process.exit(0);

const cwd = process.env.CLAUDE_PROJECT_DIR || input.cwd;
// Git Bash on Windows often lacks ~/.cargo/bin on PATH.
const env = { ...process.env, PATH: [path.join(os.homedir(), ".cargo", "bin"), process.env.PATH].join(path.delimiter) };
const cargo = (...args) => spawnSync("cargo", args, { cwd, env, encoding: "utf8" });

cargo("fmt");
const check = cargo("check", "--all-targets", "--quiet", "--message-format=short");
if (check.status !== 0) {
  const errors = (check.stderr || check.stdout || "cargo check failed").trim().split("\n").slice(-40).join("\n");
  process.stderr.write(`cargo check failed after editing ${input.tool_input.file_path}:\n${errors}`);
  process.exitCode = 2; // lets stderr flush before exit

}
