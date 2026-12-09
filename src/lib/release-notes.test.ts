import { describe, expect, it } from "vitest";
import { releaseNotesForApp } from "./release-notes";

describe("releaseNotesForApp", () => {
  it("drops the download table and keeps what's new", () => {
    const body = [
      "## Download",
      "",
      "| System | File |",
      "| --- | --- |",
      "| Linux | `.deb` |",
      "",
      "Files ending in `.sig` are not installers.",
      "",
      "## What's new",
      "",
      "- Faster release builds.",
      "- Provider presets.",
    ].join("\n");

    expect(releaseNotesForApp(body)).toBe(
      ["## What's new", "", "- Faster release builds.", "- Provider presets."].join("\n"),
    );
  });

  it("drops a licenses section too", () => {
    const body = [
      "## Download",
      "",
      "| Linux | `.deb` |",
      "",
      "## What's new",
      "",
      "- One change.",
      "",
      "## Licenses",
      "",
      "Third-party notices.",
    ].join("\n");

    expect(releaseNotesForApp(body)).toBe(
      ["## What's new", "", "- One change."].join("\n"),
    );
  });

  it("leaves a body without page-only sections alone", () => {
    expect(releaseNotesForApp("## What's new\n\n- One change.")).toBe(
      "## What's new\n\n- One change.",
    );
  });

  it("returns null for empty notes", () => {
    expect(releaseNotesForApp(null)).toBeNull();
    expect(releaseNotesForApp("")).toBeNull();
    expect(releaseNotesForApp("## Download\n\n| Linux | `.deb` |")).toBeNull();
  });
});
