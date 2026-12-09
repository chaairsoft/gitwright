#!/usr/bin/env node
/**
 * Builds the release body: a download table with direct asset links, then the
 * matching CHANGELOG section. Runs in CI and locally (`npm run release:notes`).
 */
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const read = (path) => readFileSync(resolve(root, path), "utf8");

const tauri = JSON.parse(read("src-tauri/tauri.conf.json"));
const packageJson = JSON.parse(read("package.json"));
const version = tauri.version;
const tag = `v${version}`;

const repository =
  process.env.GITHUB_REPOSITORY ??
  packageJson.repository?.url?.match(/github\.com[/:]([^/]+)\/([^/.]+)/)?.slice(1).join("/") ??
  "chaairsoft/gitwright";

const base = `https://github.com/${repository}/releases/download/${tag}`;
const link = (name) => `[${name}](${base}/${name})`;

const rows = [
  ["Linux, Debian/Ubuntu", link(`Gitwright_${version}_amd64.deb`)],
  ["Linux, Fedora/RHEL", link(`Gitwright-${version}-1.x86_64.rpm`)],
  ["Linux, any distribution", link(`Gitwright_${version}_amd64.AppImage`)],
  ["Windows 10/11, 64-bit", link(`Gitwright_${version}_x64-setup.exe`)],
  ["Windows, MSI installer", link(`Gitwright_${version}_x64_en-US.msi`)],
  ["macOS, Apple Silicon", link(`Gitwright_${version}_aarch64.dmg`)],
  ["macOS, Intel", link(`Gitwright_${version}_x64.dmg`)],
];

const changelog = read("CHANGELOG.md");
const lines = changelog.split(/\r?\n/);
const start = lines.findIndex((line) => line.startsWith(`## ${version}`));
if (start === -1) {
  console.error(`CHANGELOG.md has no "## ${version}" section.`);
  process.exit(1);
}
let end = lines.length;
for (let index = start + 1; index < lines.length; index += 1) {
  if (lines[index].startsWith("## ")) {
    end = index;
    break;
  }
}
const body = lines.slice(start + 1, end).join("\n").trim();
if (!body) {
  console.error(`CHANGELOG.md has an empty "## ${version}" section.`);
  process.exit(1);
}

const table = [
  "## Download",
  "",
  "| System | File |",
  "| --- | --- |",
  ...rows.map(([system, file]) => `| ${system} | ${file} |`),
  "",
  "Files ending in `.sig`, `.app.tar.gz`, and `latest.json` belong to the automatic updater; they are not installers.",
  "",
  "## What's new",
  "",
  body,
].join("\n");

process.stdout.write(`${table}\n`);
