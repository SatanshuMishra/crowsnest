import { describe, expect, it } from "vitest";
import { keepOutsideDrops, opensOutsideTheApp, refuseOutsideDrop, type DropAttempt } from "./drops";

function attempt(types: string[], defaultPrevented = false) {
  const dataTransfer = { types, dropEffect: "copy" as DataTransfer["dropEffect"] };
  const state = { prevented: defaultPrevented };
  const value: DropAttempt = {
    get defaultPrevented() {
      return state.prevented;
    },
    dataTransfer,
    preventDefault: () => {
      state.prevented = true;
    },
  };
  return { value, dataTransfer, state };
}

function dragEvent(type: "dragover" | "drop", types: string[]): Event {
  return Object.assign(new Event(type, { cancelable: true }), { dataTransfer: { types, dropEffect: "copy" } });
}

describe("refuseOutsideDrop", () => {
  it("refuses a file dragged in from outside, so the window never opens it in place of the app", () => {
    const file = attempt(["Files"]);
    refuseOutsideDrop(file.value);
    expect(file.state.prevented).toBe(true);
    expect(file.dataTransfer.dropEffect).toBe("none");
  });

  it("refuses a link dragged in from a browser or chat", () => {
    const link = attempt(["text/uri-list", "text/plain"]);
    refuseOutsideDrop(link.value);
    expect(link.state.prevented).toBe(true);
  });

  it("leaves plan and page drags inside the app alone", () => {
    const inside = attempt(["text/plain"]);
    refuseOutsideDrop(inside.value);
    expect(inside.state.prevented).toBe(false);
    expect(inside.dataTransfer.dropEffect).toBe("copy");
  });

  it("leaves a drop that a drop zone in the app already accepted", () => {
    const accepted = attempt(["Files"], true);
    expect(opensOutsideTheApp(accepted.value)).toBe(false);
    refuseOutsideDrop(accepted.value);
    expect(accepted.dataTransfer.dropEffect).toBe("copy");
  });
});

describe("keepOutsideDrops", () => {
  it("guards drag over and drop on the window until released", () => {
    const appWindow = new EventTarget();
    const release = keepOutsideDrops(appWindow);
    const over = dragEvent("dragover", ["Files"]);
    const dropped = dragEvent("drop", ["text/uri-list"]);
    appWindow.dispatchEvent(over);
    appWindow.dispatchEvent(dropped);
    expect(over.defaultPrevented).toBe(true);
    expect(dropped.defaultPrevented).toBe(true);

    release();
    const later = dragEvent("drop", ["Files"]);
    appWindow.dispatchEvent(later);
    expect(later.defaultPrevented).toBe(false);
  });

  it("ignores events that carry no drag data", () => {
    const appWindow = new EventTarget();
    keepOutsideDrops(appWindow);
    const plain = new Event("drop", { cancelable: true });
    appWindow.dispatchEvent(plain);
    expect(plain.defaultPrevented).toBe(false);
  });
});
