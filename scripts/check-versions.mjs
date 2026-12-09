#!/usr/bin/env node
/**
 * Fails when the version in package.json, Cargo.toml and tauri.conf.json
 * disagree, or when a release tag does not match that version.
 */
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const read = (path) => readFileSync(resolve(root, path), "utf8");

const packageJson = JSON.parse(read("package.json"));
const tauri = JSON.parse(read("src-tauri/tauri.conf.json"));
const cargo = read("src-tauri/Cargo.toml");

const cargoVersion = cargo.match(/^version\s*=\s*"([^"]+)"/m)?.[1];

const versions = {
  "package.json": packageJson.version,
  "Cargo.toml": cargoVersion,
  "tauri.conf.json": tauri.version,
};

const unique = new Set(Object.values(versions));
if (unique.size !== 1 || !tauri.version) {
  console.error("Version mismatch:");
  for (const [file, version] of Object.entries(versions)) {
    console.error(`  ${file}: ${version ?? "missing"}`);
  }
  process.exit(1);
}

const version = tauri.version;
const ref = process.env.GITHUB_REF_NAME ?? "";
if (process.env.GITHUB_REF_TYPE === "tag") {
  if (ref !== `v${version}`) {
    console.error(`Tag ${ref} does not match version v${version}.`);
    process.exit(1);
  }
}

console.log(`Versions match: ${version}`);
