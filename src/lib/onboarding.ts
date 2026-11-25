const KEY = "gitwright.onboarding.v1";
const LEGACY_KEY = "myworkflow.onboarding.v1";

/** True when the wizard was completed (or storage is unavailable). */
export function isOnboardingDone() {
  try {
    const legacy = localStorage.getItem(LEGACY_KEY);
    if (legacy !== null && localStorage.getItem(KEY) === null) {
      localStorage.setItem(KEY, legacy);
    }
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
