/**
 * Browser-preview bridge (development only).
 *
 * When the UI runs in a normal browser (`npm run dev`) there is no Tauri IPC, so
 * this module installs a tiny in-memory implementation of the same commands.
 * It exists purely so the interface can be developed and reviewed without the
 * desktop shell. It is never imported in a Tauri build.
 */
import type {
  BranchInfo,
  CommitInfo,
  FileStatus,
  Plan,
  PullRequest,
  RepoState,
  Settings,
} from "./types";

const now = () => Math.floor(Date.now() / 1000);

const PATCHES: Record<string, string> = {
  "src/app.ts": `diff --git a/src/app.ts b/src/app.ts
index 4f1c2ab..9be0d13 100644
--- a/src/app.ts
+++ b/src/app.ts
@@ -1,5 +1,9 @@
 export function greet(name: string) {
+  if (!name) return "hello there";
   return \`hello \${name}\`;
 }
 
+export function farewell(name: string) {
+  return \`bye \${name}\`;
+}
+
 export const VERSION = "1.0.0";
`,
  "docs/setup.md": `diff --git a/docs/setup.md b/docs/setup.md
index 1a2b3c4..5d6e7f8 100644
--- a/docs/setup.md
+++ b/docs/setup.md
@@ -1,3 +1,4 @@
 # Setup
-Run npm install.
+Run \`npm ci\` then \`npm run dev\`.
+Requires Node 20 or newer.
`,
  "NOTES.md": `diff --git a/NOTES.md b/NOTES.md
new file mode 100644
--- /dev/null
+++ b/NOTES.md
@@ -0,0 +1,2 @@
+draft notes
+keep this out of the commit
`,
  "scratch.txt": `diff --git a/scratch.txt b/scratch.txt
new file mode 100644
--- /dev/null
+++ b/scratch.txt
@@ -0,0 +1 @@
+local scratch
`,
};

function makeFiles(): FileStatus[] {
  const mk = (
    path: string,
    index: string,
    worktree: string,
    staged: boolean,
    untracked = false,
  ): FileStatus => ({
    path,
    origPath: null,
    index,
    worktree,
    staged,
    unstaged: !staged,
    untracked,
    conflicted: false,
  });
  return [
    mk("src/app.ts", "M", " ", true),
    mk("docs/setup.md", " ", "M", false),
    mk("NOTES.md", "?", "?", false, true),
    mk("scratch.txt", "?", "?", false, true),
  ];
}

function makeCommits(): CommitInfo[] {
  const base = [
    ["feat(ui): greet fallback and farewell helper", "Layla Haddad", 3600],
    ["feat: initial scaffold", "Layla Haddad", 86_400],
    ["chore(deps): bump vite to 5.4", "Omar Nasser", 172_800],
    ["fix(parser): handle empty porcelain records", "Layla Haddad", 259_200],
    ["docs: document the security model", "Sara Idris", 432_000],
    ["refactor: split git engine from commands", "Omar Nasser", 604_800],
  ] as const;
  return base.map(([summary, author, age], i) => ({
    id: `${i}0a1b2c3d4e5f60718293a4b5c6d7e8f9012345${i}`,
    shortId: ["9c50f3a", "db9f2f1", "7a1c0de", "3f8aa21", "b21e9c4", "0d7f6b2"][i],
    summary,
    author,
    time: now() - age,
  }));
}

function makeBranches(): BranchInfo[] {
  return [
    { name: "feat/ui", isHead: true, upstream: "origin/feat/ui", lastCommit: "9c50f3a", subject: "feat(ui): greet fallback and farewell helper" },
    { name: "main", isHead: false, upstream: "origin/main", lastCommit: "db9f2f1", subject: "feat: initial scaffold" },
    { name: "fix/parser", isHead: false, upstream: null, lastCommit: "3f8aa21", subject: "fix(parser): handle empty porcelain records" },
    { name: "chore/deps", isHead: false, upstream: "origin/chore/deps", lastCommit: "7a1c0de", subject: "chore(deps): bump vite to 5.4" },
  ];
}

let files = makeFiles();
let commits = makeCommits();
let branches = makeBranches();
let branch = "feat/ui";
let ahead = 1;

function buildState(): RepoState {
  const protectedBranch = branch === "main" || branch === "master";
  return {
    summary: {
      root: "/home/dev/projects/demo-repo",
      name: "demo-repo",
      branch,
      detached: false,
      head: commits[0]?.shortId ?? null,
      upstream: `origin/${branch}`,
      ahead,
      behind: 0,
      remotes: ["origin"],
      remoteUrl: "git@github.com:acme/demo-repo.git",
      defaultRemote: "origin",
      defaultBranch: "main",
      protectedBranch,
      hasCommits: commits.length > 0,
    },
    files: files.map((f) => ({ ...f })),
    branches: branches.map((b) => ({ ...b, isHead: b.name === branch })),
    commits: commits.map((c) => ({ ...c })),
  };
}

let tags = [
  { name: "v1.0.0", shortOid: "db9f2f1", subject: "feat: initial scaffold" },
  { name: "v1.0.0-rc.1", shortOid: "0d7f6b2", subject: "refactor: split git engine from commands" },
];

let remotes = [{ name: "origin", url: "git@github.com:acme/demo-repo.git" }];

let pulls: PullRequest[] = [
  {
    number: 42,
    title: "feat(ui): greet fallback and farewell helper",
    state: "OPEN",
    draft: false,
    head: "feat/ui",
    base: "main",
    url: "https://github.com/acme/demo-repo/pull/42",
    author: "layla",
    updatedAt: new Date(Date.now() - 3_600_000).toISOString(),
    review: "APPROVED",
    mergeable: "MERGEABLE",
  },
  {
    number: 41,
    title: "chore(deps): bump vite and tauri plugins",
    state: "OPEN",
    draft: true,
    head: "chore/deps",
    base: "main",
    url: "https://github.com/acme/demo-repo/pull/41",
    author: "omar",
    updatedAt: new Date(Date.now() - 172_800_000).toISOString(),
    review: "REVIEW_REQUIRED",
    mergeable: "CONFLICTING",
  },
  {
    number: 39,
    title: "fix(parser): handle empty porcelain records",
    state: "MERGED",
    draft: false,
    head: "fix/parser",
    base: "main",
    url: "https://github.com/acme/demo-repo/pull/39",
    author: "sara",
    updatedAt: new Date(Date.now() - 604_800_000).toISOString(),
    review: "APPROVED",
    mergeable: "UNKNOWN",
  },
];

const delay = (ms = 350) => new Promise((r) => setTimeout(r, ms));

const settings: Settings = {
  baseUrl: "https://opencode.ai/zen/v1",
  model: "deepseek-v4.1-flash",
  fastModel: "deepseek-v4.1-flash",
  apiKey: "",
  protectMain: true,
  hasApiKey: true,
  keyStorage: "keychain",
  recentRepos: [
    { path: "/home/dev/projects/demo-repo", name: "demo-repo", lastOpened: now() },
    { path: "/home/dev/projects/api-gateway", name: "api-gateway", lastOpened: now() - 86_400 },
  ],
};

function findFile(path: string) {
  return files.find((f) => f.path === path);
}

export function installMockBridge() {
  const handlers: Record<string, (args: Record<string, unknown>) => unknown> = {
    get_settings: () => ({ ...settings }),
    save_settings: (args) => {
      Object.assign(settings, args.settings as Settings);
      return { ...settings, apiKey: "" };
    },
    open_repo: () => buildState(),
    clone_repo: () => buildState(),
    cancel_clone: () => null,
    refresh: () => buildState(),
    file_diff: (args) => {
      const path = String(args.file);
      const staged = Boolean(args.staged);
      const file = findFile(path);
      const patch = PATCHES[path] ?? "";
      const additions = patch.split("\n").filter((l) => l.startsWith("+") && !l.startsWith("+++")).length;
      const deletions = patch.split("\n").filter((l) => l.startsWith("-") && !l.startsWith("---")).length;
      return {
        path,
        patch: file ? patch : "",
        binary: false,
        additions,
        deletions,
        truncated: false,
        staged,
      };
    },
    stage: (args) => {
      for (const p of args.paths as string[]) {
        const f = findFile(p);
        if (f) {
          f.staged = true;
          f.unstaged = false;
          f.index = f.untracked ? "A" : "M";
          f.worktree = " ";
        }
      }
      return buildState();
    },
    unstage: (args) => {
      for (const p of args.paths as string[]) {
        const f = findFile(p);
        if (f) {
          f.staged = false;
          f.unstaged = true;
          f.index = " ";
          f.worktree = f.untracked ? "?" : "M";
        }
      }
      return buildState();
    },
    commit: (args) => {
      const message = String(args.message);
      const oid = Math.random().toString(16).slice(2).padEnd(40, "0");
      commits = [
        {
          id: oid,
          shortId: oid.slice(0, 7),
          summary: message.split("\n")[0],
          author: "You",
          time: now(),
        },
        ...commits,
      ];
      files = files.filter((f) => !f.staged);
      ahead += 1;
      return { oid, state: buildState() };
    },
    create_branch: (args) => {
      const name = String(args.name);
      branches = [
        { name, isHead: true, upstream: null, lastCommit: commits[0]?.shortId ?? "", subject: "just created" },
        ...branches.map((b) => ({ ...b, isHead: false })),
      ];
      branch = name;
      return buildState();
    },
    switch_branch: (args) => {
      branch = String(args.name);
      return buildState();
    },
    delete_branch: (args) => {
      branches = branches.filter((b) => b.name !== args.name);
      return buildState();
    },
    push: () => {
      ahead = 0;
      return buildState();
    },
    pull: () => buildState(),
    generate_commit_message: () => {
      const staged = files.filter((f) => f.staged).map((f) => f.path);
      if (staged.some((p) => p.includes("app.ts"))) {
        return "feat(ui): add greet fallback and farewell helper\n\nKeep the greeting usable when no name is supplied and expose a\nfarewell helper for the new profile screen.";
      }
      return "chore: update working tree\n\nStage and describe the current changes.";
    },
    plan: (args): Plan => {
      const intent = String(args.intent).toLowerCase();
      if (intent.includes("branch") || intent.includes("commit") || intent.includes("push")) {
        return {
          rationale:
            "Put the working-tree changes on a feature branch, commit them with a conventional message, then publish the branch.",
          steps: [
            { kind: "createBranch", name: "feat/notes-cleanup", from: null },
            { kind: "commit", message: "feat(notes): add draft notes for the next release" },
            { kind: "push", branch: "feat/notes-cleanup" },
          ],
        };
      }
      return {
        rationale:
          "I cannot verify the request against the repository state, so I will not change anything.",
        steps: [{ kind: "noop", reason: "The request did not match a supported workflow." }],
      };
    },
    execute_plan: () => {
      const oid = Math.random().toString(16).slice(2).padEnd(40, "0");
      commits = [
        { id: oid, shortId: oid.slice(0, 7), summary: "feat(notes): add draft notes for the next release", author: "You", time: now() },
        ...commits,
      ];
      return {
        log: [
          "1. created and switched to `feat/notes-cleanup`",
          `2. committed ${oid.slice(0, 7)} — feat(notes): add draft notes for the next release`,
          "3. pushed `feat/notes-cleanup` to `origin`",
        ],
        state: buildState(),
        error: null,
      };
    },
    test_llm: () => "ready",
    show_main_window: () => null,
    diagnostics: () => ({
      app: "0.1.0",
      git: "git version 2.47.3",
      gh: "gh version 2.46.0",
      os: "linux",
      arch: "x86_64",
    }),
    "plugin:dialog|open": () => "/home/dev/projects/demo-repo",
    explain: (args) => {
      const q = String(args.question).toLowerCase();
      if (q.includes("push")) {
        return "Your push would be rejected when the remote has commits you do not have locally.\n\n- Fetch first (cloud icon) to see how far behind you are.\n- `feat/ui` is 1 commit ahead and 0 behind its upstream, so a plain push should work.\n- If the remote moved, switch to Plan mode and ask for a pull, or run `git pull --ff-only` manually.";
      }
      if (q.includes("release")) {
        return "The last five commits, grouped for a release note:\n\n- **feat(ui)**: greet fallback and farewell helper\n- **feat**: initial scaffold\n- **chore(deps)**: bump vite to 5.4\n\nSwitch to Plan mode if you want me to draft the actual notes.";
      }
      return "On `feat/ui` you have one staged file (`src/app.ts`) and three uncommitted paths.\n\n- `src/app.ts` adds a greet fallback and a farewell helper.\n- `docs/setup.md` still says `npm install`.\n- `NOTES.md` and `scratch.txt` are untracked.\n\nSuggested checks: run `npm run dev`, call `greet(\"\")`, and open the profile screen.";
    },
    reflog: () => [
      { index: 0, selector: "HEAD@{0}", oid: commits[0]?.id ?? "", shortOid: commits[0]?.shortId ?? "", action: "commit", subject: commits[0]?.summary ?? "" },
      { index: 1, selector: "HEAD@{1}", oid: commits[1]?.id ?? "", shortOid: commits[1]?.shortId ?? "", action: "commit", subject: commits[1]?.summary ?? "" },
      { index: 2, selector: "HEAD@{2}", oid: "aaa1111", shortOid: "aaa1111", action: "checkout", subject: "moving from main to feat/ui" },
      { index: 3, selector: "HEAD@{3}", oid: "bbb2222", shortOid: "bbb2222", action: "stash", subject: "WIP on feat/ui: draft notes" },
    ],
    undo_last_commit: () => {
      commits = commits.slice(1);
      ahead = 0;
      return buildState();
    },
    branch_from: (args) => {
      const name = String(args.name);
      if (!branches.some((b) => b.name === name)) {
        branches = [
          { name, isHead: true, upstream: null, lastCommit: String(args.oid).slice(0, 7), subject: "recovered from reflog" },
          ...branches.map((b) => ({ ...b, isHead: false })),
        ];
      }
      branch = name;
      return buildState();
    },
    list_tags: () => tags.map((t) => ({ ...t })),
    create_tag: (args) => {
      const name = String(args.name);
      tags = [
        { name, shortOid: commits[0]?.shortId ?? "0000000", subject: String(args.message ?? "") },
        ...tags.filter((t) => t.name !== name),
      ];
      return buildState();
    },
    delete_tag: (args) => {
      tags = tags.filter((t) => t.name !== args.name);
      return buildState();
    },
    list_remotes: () => remotes.map((r) => ({ ...r })),
    remote_add: (args) => {
      remotes = [...remotes, { name: String(args.name), url: String(args.url) }];
      return buildState();
    },
    remote_set_url: (args) => {
      remotes = remotes.map((r) =>
        r.name === args.name ? { ...r, url: String(args.url) } : r,
      );
      return buildState();
    },
    remote_remove: (args) => {
      remotes = remotes.filter((r) => r.name !== args.name);
      return buildState();
    },
    compare_branches: (args) => {
      const head = String(args.head);
      const list = commits.slice(0, head === "feat/ui" ? 1 : 3);
      return {
        base: String(args.base),
        head,
        ahead: list.length,
        behind: 0,
        commits: list.map((c) => ({ ...c })),
        files: [
          { path: "src/app.ts", additions: 5, deletions: 0 },
          { path: "docs/setup.md", additions: 2, deletions: 1 },
        ],
        additions: 7,
        deletions: 1,
      };
    },
    file_history: () => commits.slice(0, 4).map((c) => ({ ...c })),
    commit_details: (args) => {
      const c = commits.find((x) => x.id === args.oid) ?? commits[0];
      const files = [
        { path: "src/app.ts", additions: 5, deletions: 0 },
        { path: "docs/setup.md", additions: 2, deletions: 1 },
        { path: "NOTES.md", additions: 2, deletions: 0 },
      ];
      return {
        oid: c.id,
        shortOid: c.shortId,
        author: c.author,
        authorEmail: "author@example.com",
        authorTime: c.time,
        committer: c.author,
        committerTime: c.time,
        subject: c.summary,
        body: "",
        parents: commits.length > 1 ? [commits[1].id] : [],
        files,
        additions: files.reduce((n, f) => n + f.additions, 0),
        deletions: files.reduce((n, f) => n + f.deletions, 0),
        isMerge: false,
      };
    },
    commit_file_diff: (args) => {
      const patch = PATCHES[String(args.path)] ?? "";
      const additions = patch.split("\n").filter((l) => l.startsWith("+") && !l.startsWith("+++")).length;
      const deletions = patch.split("\n").filter((l) => l.startsWith("-") && !l.startsWith("---")).length;
      return {
        path: String(args.path),
        patch,
        binary: false,
        additions,
        deletions,
        truncated: false,
      };
    },
    blame: (args) => {
      const path = String(args.path);
      const lines = String(PATCHES[path] ?? "one\ntwo\nthree\n")
        .split("\n")
        .slice(0, 12)
        .map((content, i) => ({
          oid: commits[i % 3]?.id ?? "0".repeat(40),
          shortOid: commits[i % 3]?.shortId ?? "0000000",
          author: commits[i % 3]?.author ?? "You",
          authorTime: commits[i % 3]?.time ?? Math.floor(Date.now() / 1000),
          summary: commits[i % 3]?.summary ?? "uncommitted",
          lineNo: i + 1,
          content: content || " ",
        }));
      return { path, revision: args.rev ?? null, lines, truncated: false, binary: false };
    },
    search_commits: (args) => {
      const q = String(args.query).toLowerCase();
      return commits.filter((c) => c.summary.toLowerCase().includes(q)).map((c) => ({ ...c }));
    },
    fetch: () => buildState(),
    discard: (args) => {
      const paths = args.paths as string[];
      files = files.filter((f) => !paths.includes(f.path));
      return buildState();
    },
    apply_patch: (args) => {
      const path = String(args.path);
      const reverse = Boolean(args.reverse);
      const f = findFile(path);
      if (f) {
        f.staged = !reverse;
        f.unstaged = reverse;
        f.index = reverse ? " " : "M";
        f.worktree = reverse ? "M" : " ";
      }
      return buildState();
    },
    stash_list: () => [
      { index: 0, refName: "stash@{0}", oid: "9f3a1c2", message: "WIP on feat/ui: draft notes" },
      { index: 1, refName: "stash@{1}", oid: "1b7ee04", message: "myworkflow stash" },
    ],
    stash_push: () => {
      files = [];
      return buildState();
    },
    stash_apply: () => buildState(),
    stash_pop: () => buildState(),
    stash_drop: () => buildState(),
    generate_pr_description: () => ({
      title: "feat(ui): greet fallback and farewell helper",
      body:
        "## Summary\n\nAdds a fallback greeting and a farewell helper so the profile screen can reuse the copy.\n\n## Changes\n\n- return \"hello there\" when no name is supplied\n- add `farewell()`\n- update setup docs\n\n## Testing\n\n- run `npm run dev` and call `greet(\"\")`\n- check the profile screen copy",
    }),
    generate_release_notes: () =>
      "## Features\n\n- Add a greet fallback and a farewell helper\n- Publish the first public release\n\n## Fixes\n\n- Handle empty porcelain records in the parser\n\n## Other\n\n- Bump Vite to 5.4",
    audit_tail: () => [
      {
        ts: now() - 30,
        action: "commit",
        ok: true,
        detail: '{"repo":"/home/dev/projects/demo-repo","message":"feat(ui): greet fallback and farewell helper","amend":false}',
        error: null,
      },
      {
        ts: now() - 600,
        action: "apply_patch",
        ok: true,
        detail: '{"path":"src/app.ts","bytes":214,"reverse":false}',
        error: null,
      },
      {
        ts: now() - 900,
        action: "push",
        ok: false,
        detail: '{"remote":"origin","branch":"feat/ui"}',
        error: "fatal: the remote end hung up unexpectedly",
      },
    ],
    gh_status: () => ({
      installed: true,
      authenticated: true,
      version: "gh version 2.46.0",
      account: "layla",
      message: "gh is ready.",
    }),
    list_prs: (args) => {
      const filter = String(args.state);
      return pulls
        .filter((p) => (filter === "all" ? true : p.state.toLowerCase() === filter))
        .map((p) => ({ ...p }));
    },
    create_pr: (args) => {
      const spec = args.spec as {
        title: string;
        body: string;
        base: string;
        head: string;
        draft: boolean;
      };
      const number = pulls.reduce((max, p) => Math.max(max, p.number), 0) + 1;
      pulls = [
        {
          number,
          title: spec.title,
          state: "OPEN",
          draft: spec.draft,
          head: spec.head,
          base: spec.base,
          url: `https://github.com/acme/demo-repo/pull/${number}`,
          author: "layla",
          updatedAt: new Date().toISOString(),
          review: null,
          mergeable: "MERGEABLE",
        },
        ...pulls,
      ];
      return { url: `https://github.com/acme/demo-repo/pull/${number}`, number };
    },
    merge_pr: (args) => {
      const number = Number(args.number);
      pulls = pulls.map((p) =>
        p.number === number ? { ...p, state: "MERGED", mergeable: "UNKNOWN" } : p,
      );
      return null;
    },
    pr_details: (args) => {
      const number = Number(args.number);
      const pr = pulls.find((p) => p.number === number);
      if (!pr) throw new Error("PR not found");
      return {
        ...pr,
        body:
          "## Summary\n\nAdds a fallback greeting and a farewell helper.\n\n## Testing\n\n- run the app\n- call greet(\"\")",
        createdAt: pr.updatedAt,
        additions: 42,
        deletions: 7,
        changedFiles: 3,
        checks: [
          { name: "build", state: "SUCCESS" },
          { name: "lint", state: "SUCCESS" },
          { name: "e2e", state: "FAILURE" },
          { name: "deploy-preview", state: "PENDING" },
        ],
        reviews: [
          { author: "omar", state: "APPROVED", body: "lgtm", submittedAt: pr.updatedAt },
          { author: "sara", state: "COMMENTED", body: "nit: rename", submittedAt: pr.updatedAt },
        ],
        commits: commits.slice(0, 2).map((c) => ({
          oid: c.id,
          shortOid: c.shortId,
          headline: c.summary,
          author: c.author,
        })),
        files: [
          { path: "src/app.ts", additions: 5, deletions: 0 },
          { path: "docs/setup.md", additions: 2, deletions: 1 },
          { path: "NOTES.md", additions: 2, deletions: 0 },
        ],
      };
    },
    review_pr: () => null,
    set_pr_draft: (args) => {
      const number = Number(args.number);
      pulls = pulls.map((p) => (p.number === number ? { ...p, draft: Boolean(args.draft) } : p));
      return null;
    },
    set_pr_state: (args) => {
      const number = Number(args.number);
      pulls = pulls.map((p) =>
        p.number === number
          ? { ...p, state: args.action === "close" ? "CLOSED" : "OPEN" }
          : p,
      );
      return null;
    },
    edit_pr: (args) => {
      const number = Number(args.number);
      pulls = pulls.map((p) =>
        p.number === number
          ? {
              ...p,
              title: args.title ? String(args.title) : p.title,
            }
          : p,
      );
      return null;
    },
    set_auto_merge: () => null,
    create_release: (args) => {
      const spec = args.spec as { tag: string };
      return { url: `https://github.com/acme/demo-repo/releases/tag/${spec.tag}`, number: null };
    },
  };

  (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {
    invoke: async (cmd: string, args: Record<string, unknown> = {}) => {
      await delay();
      const handler = handlers[cmd];
      if (!handler) throw new Error(`mock bridge: unhandled command "${cmd}"`);
      return handler(args);
    },
    transformCallback: (cb: unknown) => cb,
    metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main" } },
    convertFileSrc: (p: string) => p,
  };
}
