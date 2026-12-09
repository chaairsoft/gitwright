import { describe, expect, it } from "vitest";
import { installCommands } from "./system";
import type { DiagnosticsInfo } from "./types";

const base: DiagnosticsInfo = {
  app: "0.1.0",
  git: "git version 2.43.0",
  os: "linux",
  arch: "x86_64",
  gitFound: true,
  packageManager: "apt",
};

describe("installCommands", () => {
  it("matches the Linux distribution family", () => {
    expect(installCommands(base).git).toBe("sudo apt install git");
    expect(installCommands({ ...base, packageManager: "dnf" }).git).toBe(
      "sudo dnf install git",
    );
    expect(installCommands({ ...base, packageManager: "pacman" }).git).toBe(
      "sudo pacman -S git",
    );
  });

  it("uses winget and brew where they exist", () => {
    const windows = installCommands({
      ...base,
      os: "windows",
      packageManager: "winget",
    });
    expect(windows.git).toContain("winget install");

    const mac = installCommands({ ...base, os: "macos", packageManager: "brew" });
    expect(mac.git).toBe("xcode-select --install");
  });

  it("shows documentation instead of guessing", () => {
    const unknown = installCommands({ ...base, packageManager: "" });
    expect(unknown.git).toBe("");
    expect(unknown.gitDocs).toContain("git-scm.com");

    const windowsWithoutWinget = installCommands({
      ...base,
      os: "windows",
      packageManager: "",
    });
    expect(windowsWithoutWinget.git).toBe("");
  });
});
