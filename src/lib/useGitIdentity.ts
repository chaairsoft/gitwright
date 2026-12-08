import { useCallback, useEffect, useState } from "react";
import { api, errorText } from "./ipc";
import type { GitIdentity } from "./types";

/**
 * Reads the identity git would use for this repository. It is re-read when the
 * repository changes and when the window regains focus, because the user may
 * have fixed it in a terminal.
 */
export function useGitIdentity(root: string | null) {
  const [identity, setIdentity] = useState<GitIdentity | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const reload = useCallback(() => {
    // `root: null` is valid: it reads the user-level identity, which the
    // system check needs before any repository is open.
    setLoading(true);
    setError(null);
    api
      .gitIdentity(root)
      .then(setIdentity)
      .catch((err) => {
        setIdentity(null);
        setError(errorText(err));
      })
      .finally(() => setLoading(false));
  }, [root]);

  useEffect(() => {
    reload();
  }, [reload]);

  useEffect(() => {
    const onFocus = () => reload();
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, [reload]);

  return { identity, loading, error, reload };
}
