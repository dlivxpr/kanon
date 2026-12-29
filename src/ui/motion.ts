import {
  createMotion,
  LayoutAnimation,
  reduceMotion,
  type Motion,
  type MotionSpec,
} from "nsh";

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
export const TOOLBAR_ENTER_DISTANCE_PT = -4;
export const PRESS_SCALE_BUTTON = 0.97;
export const PRESS_SCALE_ICON = 0.95;
export const PRESS_SCALE_CIRCLE = 0.9;

/** Tailwind duration classes aligned with the motion tokens. */
export const DURATION_INSTANT_CLASS = "duration-120";
export const DURATION_FAST_CLASS = "duration-180";
export const DURATION_BASE_CLASS = "duration-240";
export const DURATION_SLOW_CLASS = "duration-320";

/** Modal animation honoring the OS/test reduced-motion setting. */
export const modalAnimation = (): "fade" | "none" => (reduceMotion() ? "none" : "fade");

/** Press scale factor honoring reduced motion (`1.0` when reduced). */
export const pressScale = (scale: number): number => (reduceMotion() ? 1 : scale);

/** Popup starting/ending opacity honoring reduced motion (`1.0` when reduced). */
export const popupFadeOpacity = (): number => (reduceMotion() ? 1 : 0);

function createEnterMotion(spec: MotionSpec): Motion {
  return reduceMotion() ? createMotion() : createMotion({ enter: spec });
}

/** Subtle content reveal (`opacity 0.72 -> 1`, `MOTION_FAST_MS`, ease-out). */
export function revealMotion(): Motion {
  return createEnterMotion({
    duration: MOTION_FAST_MS,
    easing: "easeOut",
    keyframes: { opacity: [0.72, 1] },
  });
}

/** Toolbar entrance (`opacity 0.55 -> 1`, `translateY -4 -> 0`, `MOTION_BASE_MS`). */
export function toolbarEnterMotion(): Motion {
  return createEnterMotion({
    duration: MOTION_BASE_MS,
    easing: "easeOut",
    keyframes: {
      opacity: [0.55, 1],
      translateY: [TOOLBAR_ENTER_DISTANCE_PT, 0],
    },
  });
}

/** Find bar entrance (`opacity 0 -> 1`, `translateY -4 -> 0`, `MOTION_FAST_MS`). */
export function findBarEnterMotion(): Motion {
  return createEnterMotion({
    duration: MOTION_FAST_MS,
    easing: "easeOut",
    keyframes: {
      opacity: [0, 1],
      translateY: [TOOLBAR_ENTER_DISTANCE_PT, 0],
    },
  });
}

/** Dialog card entrance (`opacity 0 -> 1`, `translateY 10 -> 0`, `scale 0.97 -> 1`). */
export function dialogEnterMotion(): Motion {
  return createEnterMotion({
    duration: MOTION_SLOW_MS,
    easing: "easeOut",
    keyframes: {
      opacity: [0, 1],
      translateY: [DIALOG_RISE_PT, 0],
      scale: [DIALOG_ENTER_SCALE, 1],
    },
  });
}

/** Task check-mark entrance spring (`opacity 0 -> 1`, `scale 0.7 -> 1`). */
export function checkEnterMotion(): Motion {
  return createEnterMotion({
    duration: MOTION_FAST_MS,
    easing: "easeOut",
    keyframes: {
      opacity: [0, 1],
      scale: [0.7, 1],
    },
    spring: { stiffness: 280, damping: 16, mass: 1 },
  });
}

/** Schedules a native layout transition for tab switches unless reduced motion is on. */
export function animateTabChange(): void {
  if (reduceMotion()) return;
  LayoutAnimation.configureNext(
    LayoutAnimation.create(MOTION_FAST_MS, "easeInEaseOut", "opacity"),
  );
}

/** Schedules a native layout transition for sidebar/panel toggles unless reduced motion is on. */
export function animatePanelChange(): void {
  if (reduceMotion()) return;
  LayoutAnimation.configureNext({
    duration: MOTION_BASE_MS,
    update: { type: "easeInEaseOut" },
  });
}
