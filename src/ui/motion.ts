import { createMotion, LayoutAnimation, type Motion, reduceMotion } from "nsh";

/** Instant state swaps (hover washes, border/color transitions). */
export const MOTION_INSTANT_MS = 120;
/** Fast control feedback (press scales, popups, tabs, find bar, check spring). */
export const MOTION_FAST_MS = 180;
/** Base structural transitions (toolbar entrance, sidebar/panel layout changes). */
export const MOTION_BASE_MS = 240;
/** Slow modal entrances (dialog cards). */
export const MOTION_SLOW_MS = 320;

export const DIALOG_RISE_PT = 10;
export const DIALOG_ENTER_SCALE = 0.97;

/** Tailwind duration classes aligned with the motion tokens. */
export const DURATION_INSTANT_CLASS = "duration-120";
export const DURATION_FAST_CLASS = "duration-180";

/** Tailwind active press scale classes aligned with motion tokens (reactive to Reduce Motion). */
export const ACTIVE_SCALE_BUTTON_CLASS = "motion-safe:active:scale-[0.97]";
export const ACTIVE_SCALE_ICON_CLASS = "motion-safe:active:scale-95";
export const ACTIVE_SCALE_CIRCLE_CLASS = "motion-safe:active:scale-90";

/** Reactive modal animation helper (call inside a JSX prop binding, never snapshot at setup). */
export const modalAnimation = (): "fade" | "none" => (reduceMotion() ? "none" : "fade");

/** Subtle content reveal (`opacity 0.72 -> 1`, `MOTION_FAST_MS`, ease-out). NSH honors Reduce Motion natively. */
export function revealMotion(): Motion {
  return createMotion({
    enter: {
      duration: MOTION_FAST_MS,
      easing: "easeOut",
      keyframes: { opacity: [0.72, 1] },
    },
  });
}

/** Dialog card entrance (`opacity 0 -> 1`, `translateY 10 -> 0`, `scale 0.97 -> 1`). NSH honors Reduce Motion natively. */
export function dialogEnterMotion(): Motion {
  return createMotion({
    enter: {
      duration: MOTION_SLOW_MS,
      easing: "easeOut",
      keyframes: {
        opacity: [0, 1],
        translateY: [DIALOG_RISE_PT, 0],
        scale: [DIALOG_ENTER_SCALE, 1],
      },
    },
  });
}

/** Task check-mark entrance spring (`opacity 0 -> 1`, `scale 0.7 -> 1`). NSH honors Reduce Motion natively. */
export function checkEnterMotion(): Motion {
  return createMotion({
    enter: {
      duration: MOTION_FAST_MS,
      easing: "easeOut",
      keyframes: {
        opacity: [0, 1],
        scale: [0.7, 1],
      },
      spring: { stiffness: 280, damping: 16, mass: 1 },
    },
  });
}

/** Schedules a native layout transition for tab switches (NSH skips it under Reduce Motion). */
export function animateTabChange(): void {
  LayoutAnimation.configureNext(LayoutAnimation.create(MOTION_FAST_MS, "easeInEaseOut", "opacity"));
}

/** Schedules a native layout transition for sidebar/panel toggles (NSH skips it under Reduce Motion). */
export function animatePanelChange(): void {
  LayoutAnimation.configureNext({
    duration: MOTION_BASE_MS,
    update: { type: "easeInEaseOut" },
  });
}
