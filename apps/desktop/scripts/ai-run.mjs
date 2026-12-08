import { spawnSync } from "node:child_process";

const [, , cmd, ...args] = process.argv;
if (!cmd) {
  console.error("Usage: node scripts/ai-run.mjs <command> [...args]");
  process.exit(1);
}

const isWin = process.platform === "win32";
const res = spawnSync(cmd, args, {
  shell: isWin,
  encoding: "utf-8",
});

if (res.status === 0) {
  console.log("OK (0 errors)");
  process.exit(0);
}

const out = [res.stdout, res.stderr].filter(Boolean).join("\n").trim();
const lines = out ? out.split(/\r?\n/) : ["Command failed without output"];
console.error(lines.slice(-40).join("\n"));
process.exit(res.status ?? 1);
