// Gán version (vd 0.2.0) vào package.json, tauri.conf.json, Cargo.toml.
// Dùng trong CI: node scripts/set-version.mjs 0.2.0
import { readFileSync, writeFileSync } from "node:fs";

const version = (process.argv[2] ?? "").replace(/^v/, "");
if (!/^\d+\.\d+\.\d+([-+].+)?$/.test(version)) {
  console.error(`Version không hợp lệ: "${process.argv[2]}" (cần dạng 1.2.3)`);
  process.exit(1);
}

for (const file of ["package.json", "src-tauri/tauri.conf.json"]) {
  const json = JSON.parse(readFileSync(file, "utf8"));
  json.version = version;
  writeFileSync(file, JSON.stringify(json, null, 2) + "\n");
}

const cargo = "src-tauri/Cargo.toml";
const toml = readFileSync(cargo, "utf8").replace(/^version = ".*"$/m, `version = "${version}"`);
writeFileSync(cargo, toml);

console.log(`Đã đặt version ${version}`);
