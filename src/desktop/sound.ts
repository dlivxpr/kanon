import { Sound } from "nsh";

import completionToneUrl from "../../assets/completion-tone.wav";

let loadedSound: Sound | null = null;
let loadingPromise: Promise<Sound | null> | null = null;

/**
 * Preloads the bundled completion tone once so subsequent Task completions
 * play immediately with zero synthesis or decoding overhead.
 *
 * Failures (missing audio capability or unsupported device) are ignored and
 * cached so playback degrades silently without retrying on every click.
 */
export function preloadCompletionSound(): Promise<Sound | null> {
  if (loadedSound) {
    return Promise.resolve(loadedSound);
  }
  if (loadingPromise) {
    return loadingPromise;
  }
  let request: Promise<Sound>;
  try {
    request = Sound.load(completionToneUrl);
  } catch {
    loadingPromise = Promise.resolve(null);
    return loadingPromise;
  }
  loadingPromise = request.then(
    (sound) => {
      loadedSound = sound;
      return sound;
    },
    () => null,
  );
  return loadingPromise;
}

/**
 * Plays the preloaded Task completion tone.
 *
 * Falls back silently when audio is unavailable or disposed. If startup
 * preloading is still in flight, plays as soon as the single load resolves.
 */
export function playCompletionSound(): void {
  if (loadedSound) {
    try {
      loadedSound.play();
    } catch {
      // Ignore playback errors (disposed handle or unavailable audio device).
    }
    return;
  }
  void preloadCompletionSound().then((sound) => {
    if (!sound) return;
    try {
      sound.play();
    } catch {
      // Ignore playback errors (disposed handle or unavailable audio device).
    }
  });
}
