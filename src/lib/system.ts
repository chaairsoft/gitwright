import type { DiagnosticsInfo } from "./types";

export interface InstallCommands {
  git: string;
  gh: string;
  gitDocs: string;
  ghDocs: string;
}

const GIT_DOCS = "https://git-scm.com/downloads";
const GH_DOCS = "https://github.com/cli/cli#installation";

function commands(git: string, gh: string): InstallCommands {
  return { git, gh, gitDocs: GIT_DOCS, ghDocs: GH_DOCS };
}

/**
 * The commands a user would run to install the two tools this app needs, in
 * the package manager their machine actually has. Nothing is executed here:
 * the commands are shown and copied, and the user stays in control.
 */
export function installCommands(diagnostics: DiagnosticsInfo | null): InstallCommands {
  if (!diagnostics) return commands("", "");

  if (diagnostics.os === "windows") {
    if (diagnostics.packageManager !== "winget") return commands("", "");
    return commands(
      "winget install --id Git.Git -e --source winget",
      "winget install --id GitHub.cli -e --source winget",
    );
  }

  if (diagnostics.os === "macos") {
    return commands(
      "xcode-select --install",
      diagnostics.packageManager === "brew" ? "brew install gh" : "",
    );
  }

  switch (diagnostics.packageManager) {
    case "apt":
      return commands("sudo apt install git", "sudo apt install gh");
    case "dnf":
      return commands("sudo dnf install git", "sudo dnf install gh");
    case "pacman":
      return commands("sudo pacman -S git", "sudo pacman -S github-cli");
    case "zypper":
      return commands("sudo zypper install git", "sudo zypper install gh");
    default:
      return commands("", "");
  }
}
