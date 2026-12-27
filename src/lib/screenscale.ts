/**
 * Tells a viewer when the screen's scale factor changes under it.
 *
 * The factor moves when a window is dragged to a monitor with another scale or
 * when the reader changes the scale in the system settings. Neither has to
 * resize the page area, so a `ResizeObserver` does not see it.
 */

/** Device pixels per CSS pixel now; 1 where the webview reports none. */
export function screenScale(): number {
  return window.devicePixelRatio || 1;
}

/**
 * Calls `changed` with the new factor each time it changes, until the returned
 * function is called.
 *
 * A media query can only ask about one factor, so each change replaces the
 * query with one for the factor it changed to. The query is a range rather than
 * an equality: a factor such as 1.1 is reported with rounding noise, and an
 * equality that does not match at the start never stops matching either.
 */
export function watchScreenScale(changed: (scale: number) => void): () => void {
  let scale = screenScale();
  let query: MediaQueryList;
  const look = (): void => {
    query.removeEventListener("change", look);
    const now = screenScale();
    const moved = now !== scale;
    scale = now;
    watch();
    if (moved) changed(now);
  };
  const watch = (): void => {
    query = window.matchMedia(
      `(min-resolution: ${scale - 0.005}dppx) and (max-resolution: ${scale + 0.005}dppx)`,
    );
    query.addEventListener("change", look);
  };
  watch();
  return () => query.removeEventListener("change", look);
}
