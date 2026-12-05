import { describe, expect, it, vi } from "vitest";
import { onBeforeClose, windowFrame, windowGesture } from "./window";

const native = vi.hoisted(() => ({ close: vi.fn(() => Promise.resolve()) }));
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => native }));

describe("windowGesture", () => {
  it("drags the window from a single primary press on the bar", () => {
    expect(windowGesture(0, 1, false)).toBe("drag");
  });

  it("maximizes or restores the window on a double press", () => {
    expect(windowGesture(0, 2, false)).toBe("toggleMaximize");
  });

  it("leaves presses on controls and other buttons to the page", () => {
    expect(windowGesture(0, 1, true)).toBeNull();
    expect(windowGesture(2, 1, false)).toBeNull();
    expect(windowGesture(1, 2, false)).toBeNull();
  });
});

describe("windowFrame.close", () => {
  it("waits for work registered before close, such as saving plans, then closes the window", async () => {
    native.close.mockClear();
    let finish = (): void => undefined;
    const saving = new Promise<void>((resolve) => {
      finish = resolve;
    });
    const stop = onBeforeClose(() => saving);
    windowFrame.close();
    await Promise.resolve();
    expect(native.close).not.toHaveBeenCalled();
    finish();
    await vi.waitFor(() => expect(native.close).toHaveBeenCalledTimes(1));
    stop();
  });

  it("still closes when that work fails, and stops waiting once it is removed", async () => {
    native.close.mockClear();
    const stop = onBeforeClose(() => Promise.reject(new Error("disk full")));
    windowFrame.close();
    await vi.waitFor(() => expect(native.close).toHaveBeenCalledTimes(1));
    stop();
    const never = vi.fn(() => new Promise<void>(() => undefined));
    onBeforeClose(never)();
    windowFrame.close();
    await vi.waitFor(() => expect(native.close).toHaveBeenCalledTimes(2));
    expect(never).not.toHaveBeenCalled();
  });
});
