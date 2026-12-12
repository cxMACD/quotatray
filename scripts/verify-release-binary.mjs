import fs from "node:fs";
import path from "node:path";

const exePath =
  process.argv[2] ||
  path.resolve("src-tauri", "target", "release", process.platform === "win32" ? "quotatray.exe" : "quotatray");
const distAssetsDir = path.resolve("dist", "assets");

if (!fs.existsSync(exePath)) {
  console.error(`[FAIL] Release binary not found: ${exePath}`);
  process.exit(1);
}
if (!fs.existsSync(distAssetsDir)) {
  console.error(`[FAIL] Frontend dist/assets directory missing: ${distAssetsDir}`);
  process.exit(1);
}

const assetFiles = fs.readdirSync(distAssetsDir).filter((f) => f.endsWith(".js") || f.endsWith(".css"));
if (assetFiles.length < 2) {
  console.error(`[FAIL] Expected built .js and .css bundles in ${distAssetsDir}, found: ${assetFiles.join(", ")}`);
  process.exit(1);
}

const buf = fs.readFileSync(exePath);
for (const file of assetFiles) {
  if (!buf.includes(Buffer.from(file))) {
    console.error(
      `[FAIL] Release binary is missing embedded asset '${file}'! Was it compiled without 'tauri/custom-protocol'?`,
    );
    process.exit(1);
  }
}

console.log(
  `[PASS] Verified standalone embedded frontend assets (${assetFiles.join(", ")}) inside ${exePath} (${(buf.length / 1048576).toFixed(2)} MB).`,
);
