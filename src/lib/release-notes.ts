/**
 * The GitHub release body doubles as the update notes. The page needs the
 * download table, but the in-app dialog does not: it only shows what changed.
 * Drop those page-only sections and keep the rest of the Markdown.
 */
export function releaseNotesForApp(notes: string | null): string | null {
  if (!notes) return null;

  const kept: string[] = [];
  let skip = false;

  for (const line of notes.split(/\r?\n/)) {
    if (/^##\s+(download|licenses?)\b/i.test(line)) {
      skip = true;
      continue;
    }
    if (skip) {
      if (/^##\s+/.test(line)) skip = false;
      else continue;
    }
    kept.push(line);
  }

  const text = kept.join("\n").replace(/\n{3,}/g, "\n\n").trim();
  return text || null;
}
