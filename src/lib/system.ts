import type { DiagnosticsInfo } from "./types";

export interface InstallCommands {
  git: string;
  gitDocs: string;
}

const GIT_DOCS = "https://git-scm.com/downloads";

function commands(git: string): InstallCommands {
  return { git, gitDocs: GIT_DOCS };
}

/**
 * The command a user would run to install Git in the package manager their
 * machine actually has. Nothing is executed here: the command is shown and
 * copied, and the user stays in control.
 */
export function installCommands(diagnostics: DiagnosticsInfo | null): InstallCommands {
  if (!diagnostics) return commands("");

  if (diagnostics.os === "windows") {
    if (diagnostics.packageManager !== "winget") return commands("");
    return commands("winget install --id Git.Git -e --source winget");
  }

  if (diagnostics.os === "macos") {
    return commands("xcode-select --install");
  }

  switch (diagnostics.packageManager) {
    case "apt":
      return commands("sudo apt install git");
    case "dnf":
      return commands("sudo dnf install git");
    case "pacman":
      return commands("sudo pacman -S git");
    case "zypper":
      return commands("sudo zypper install git");
    default:
      return commands("");
  }
}
