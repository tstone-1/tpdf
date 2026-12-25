import { afterEach, describe, expect, it, vi } from "vitest";
import { DoubleClickEdit, type EditTarget } from "./doubleclickedit";
import { MULTI_CLICK_MS } from "./clicks";
import { pageId } from "./pages";

const hit = { page: pageId(3), x: 15, y: 25, current: () => true };
function preference() {
  const data = new Map<string, string>();
  const load = () =>
    new DoubleClickEdit(() => ({
      getItem: (key) => data.get(key) ?? null,
      setItem: (key, value) => data.set(key, value),
    }));
  return { load, data };
}
afterEach(() => {
  vi.useRealTimers();
});

describe("double-click editing", () => {
  it("only opts in explicitly, keeping both choices across windows", () => {
    const { load, data } = preference();
    expect(load().enabled).toBe(false);
    load().set(true);
    expect(load().enabled).toBe(true);
    load().set(false);
    expect(load().enabled).toBe(false);
    for (const key of data.keys()) data.set(key, "yes");
    expect(load().enabled).toBe(false);
    const blocked = new DoubleClickEdit(() => {
      throw new Error("storage unavailable");
    });
    expect(blocked.enabled).toBe(false);
    blocked.set(true);
    expect(blocked.enabled).toBe(true);
  });

  it("keeps the selection by default and waits for a third press when enabled", async () => {
    vi.useFakeTimers();
    const pref = preference().load();
    const edit = vi.fn(async () => {});
    const events = new EventTarget();
    pref.request(hit, edit, events);
    await vi.advanceTimersByTimeAsync(MULTI_CLICK_MS);
    expect(edit).not.toHaveBeenCalled();
    pref.set(true);
    pref.request(hit, edit, events);
    await vi.advanceTimersByTimeAsync(MULTI_CLICK_MS - 1);
    expect(edit).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(1);
    expect(edit).toHaveBeenCalledExactlyOnceWith(
      expect.objectContaining({ page: hit.page, x: 15, y: 25 }),
    );
  });

  it.each(["pointerdown", "keydown", "wheel", "contextmenu", "blur", "disable", "stale"])(
    "cancels on %s",
    async (name) => {
      vi.useFakeTimers();
      const pref = preference().load();
      pref.set(true);
      const events = new EventTarget();
      const edit = vi.fn(async () => {});
      let valid = true;
      pref.request({ ...hit, current: () => valid }, edit, events);
      if (name === "disable") pref.set(false);
      else if (name === "stale") valid = false;
      else events.dispatchEvent(new Event(name));
      await vi.advanceTimersByTimeAsync(MULTI_CLICK_MS);
      expect(edit).not.toHaveBeenCalled();
    },
  );

  it("discards a late reply if the reader acts while the editor is loading", async () => {
    vi.useFakeTimers();
    const pref = preference().load();
    pref.set(true);
    const events = new EventTarget();
    const accepted: boolean[] = [];
    pref.request(
      hit,
      async (target: EditTarget) => {
        accepted.push(target.current());
        await new Promise((resolve) => setTimeout(resolve, 10));
        accepted.push(target.current());
      },
      events,
    );
    await vi.advanceTimersByTimeAsync(MULTI_CLICK_MS);
    events.dispatchEvent(new Event("keydown"));
    await vi.advanceTimersByTimeAsync(10);
    expect(accepted).toEqual([true, false]);
  });
});
