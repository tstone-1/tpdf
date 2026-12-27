/** Hearing that the screen's scale factor changed; `viewerscale.test.ts` has what is done with it. */

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { screenScale, watchScreenScale } from "./screenscale";
import { installFakeDom, type FakeDom } from "./testdom";

let dom: FakeDom;
beforeEach(() => {
  dom = installFakeDom();
});
afterEach(() => dom.restore());

describe("watchScreenScale", () => {
  it("reports every change, up and down, through the Windows factors", () => {
    const changed = vi.fn<(scale: number) => void>();
    watchScreenScale(changed);
    const path = [1.25, 1.5, 2, 1.5, 1.25, 1, 2, 1];
    for (const scale of path) dom.setScreenScale(scale);
    expect(changed.mock.calls.map(([scale]) => scale)).toEqual(path);
    // Each change replaced the query rather than adding one.
    expect(dom.scaleListeners()).toBe(1);
  });

  it("hears a change away from a factor with rounding noise", () => {
    dom.setScreenScale(1.100000023841858);
    const changed = vi.fn();
    watchScreenScale(changed);
    dom.setScreenScale(1.5);
    expect(changed).toHaveBeenCalledExactlyOnceWith(1.5);
  });

  it("stops when told to, also after a change", () => {
    const changed = vi.fn();
    const stop = watchScreenScale(changed);
    dom.setScreenScale(2);
    stop();
    expect(dom.scaleListeners()).toBe(0);
    dom.setScreenScale(1);
    expect(changed).toHaveBeenCalledTimes(1);
  });

  it("counts a webview that reports no factor as 1", () => {
    dom.setScreenScale(0);
    expect(screenScale()).toBe(1);
  });
});
