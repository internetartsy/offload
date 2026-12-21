// First-run guide: three short stops (find the camera, Settings, Feedback),
// shown once on first launch and again from Settings. driver.js is loaded
// only when the guide runs, so it costs nothing at startup.

export const GUIDE_KEY = "offload.guide.v1";

function store(storage) {
  if (storage) return storage;
  try {
    return globalThis.localStorage ?? null;
  } catch {
    return null; // storage switched off: treat the guide as unseen, never crash
  }
}

/** Has this computer already seen the guide? */
export function guideSeen(storage) {
  try {
    return store(storage)?.getItem(GUIDE_KEY) === "seen";
  } catch {
    return false;
  }
}

/** Remember that the guide was shown, so first launch doesn't show it again. */
export function markGuideSeen(storage) {
  try {
    store(storage)?.setItem(GUIDE_KEY, "seen");
  } catch {
    // nothing to do: worst case the guide shows once more
  }
}

/** The stops, in order. Exported so a test can check each target exists. */
export const STEPS = [
  {
    element: '[data-guide="find-camera"]',
    popover: {
      title: "Find your camera",
      description: "Switch the camera on and keep it close, then press here. Offload joins the camera's own Wi-Fi and copies the clips.",
    },
  },
  {
    element: "#tab-settings",
    popover: {
      title: "Choose where clips go",
      description: "Settings has the save folder, how clips are filed, a second copy and cloud backup.",
    },
  },
  {
    element: '[data-guide="feedback"]',
    popover: {
      title: "Tell us what happened",
      description: "If a copy doesn't go to plan, Feedback sends a report with private details taken out.",
    },
  },
];

/**
 * Run the guide. Stops whose element isn't on screen are skipped.
 * Resolves once the guide closes; marks it seen either way.
 * @param {{ storage?: Storage, doc?: Document }} [options]
 */
export async function startGuide({ storage = undefined, doc = globalThis.document } = {}) {
  const [{ driver }] = await Promise.all([import("driver.js"), import("driver.js/dist/driver.css")]);
  const steps = STEPS.filter((s) => doc?.querySelector(s.element));
  if (!steps.length) return;
  const still = globalThis.matchMedia?.("(prefers-reduced-motion: reduce)").matches ?? false;
  await new Promise((resolve) => {
    const tour = driver({
      steps,
      animate: !still,
      showProgress: steps.length > 1,
      nextBtnText: "Next",
      prevBtnText: "Back",
      doneBtnText: "Done",
      onDestroyed: () => {
        markGuideSeen(storage);
        resolve();
      },
    });
    tour.drive();
  });
}
