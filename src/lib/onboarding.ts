const KEY = "myworkflow.onboarding.v1";

/** True when the wizard was completed (or storage is unavailable). */
export function isOnboardingDone() {
  try {
    return localStorage.getItem(KEY) === "done";
  } catch {
    return true;
  }
}

export function markOnboardingDone() {
  try {
    localStorage.setItem(KEY, "done");
  } catch {
    /* private mode */
  }
}

export function resetOnboarding() {
  try {
    localStorage.removeItem(KEY);
  } catch {
    /* private mode */
  }
}
