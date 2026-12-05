import { describe, expect, it } from "vitest";
import { steppedIndex } from "./roving";

describe("arrow key stepping", () => {
  it("moves along its own axis and wraps at both ends", () => {
    expect(steppedIndex("ArrowRight", 2, 3, "horizontal")).toBe(0);
    expect(steppedIndex("ArrowLeft", 0, 3, "horizontal")).toBe(2);
    expect(steppedIndex("ArrowDown", 0, 3, "vertical")).toBe(1);
    expect(steppedIndex("ArrowUp", 1, 3, "both")).toBe(0);
  });

  it("ignores the other axis and keys it does not handle", () => {
    expect(steppedIndex("ArrowDown", 0, 3, "horizontal")).toBeNull();
    expect(steppedIndex("ArrowLeft", 1, 3, "vertical")).toBeNull();
    expect(steppedIndex("Enter", 1, 3, "both")).toBeNull();
  });

  it("jumps to the ends with Home and End, and has nowhere to go when empty", () => {
    expect(steppedIndex("Home", 2, 4, "vertical")).toBe(0);
    expect(steppedIndex("End", 0, 4, "vertical")).toBe(3);
    expect(steppedIndex("ArrowRight", 0, 0, "horizontal")).toBeNull();
  });
});
