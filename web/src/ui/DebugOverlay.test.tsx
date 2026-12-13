// @vitest-environment jsdom
import { cleanup, render } from "@testing-library/preact";
import { afterEach, describe, expect, it } from "vitest";
import { DebugOverlay } from "./DebugOverlay";

afterEach(() => { cleanup(); document.body.innerHTML = ""; });

describe("debug overlay", () => {
  it("draws one mark over each named cell, and ignores the mouse", () => {
    document.body.innerHTML = '<div class="board"><div></div><div></div><div></div></div>';
    const { container } = render(<DebugOverlay answer={{ text: "", marks: [
      { target: { kind: "cell", i: 0 }, style: "mine" }, { target: { kind: "cell", i: 2 }, style: "mine" }, { target: { kind: "cell", i: 9 }, style: "mine" }] }} />);
    expect(container.querySelectorAll('[data-debug-mark="mine"]').length).toBe(2); // cell 9 does not exist, so no mark
    expect((container.querySelector("[data-debug-overlay]") as HTMLElement).style.pointerEvents).toBe("none");
  });
  it("finds chess squares and Simon pads, labels pairs, and draws the arrow between two squares", () => {
    document.body.innerHTML = '<div class="board"><button data-drop="6"></button><button data-drop="21"></button></div><div class="simon"><button class="pad"></button><button class="pad"></button></div>';
    const { container } = render(<DebugOverlay answer={{ text: "", arrow: { from: 6, to: 21 }, marks: [
      { target: { kind: "square", sq: 6 }, style: "next" }, { target: { kind: "pad", i: 1 }, style: "next" }, { target: { kind: "cell", i: 0 }, style: "pair", hue: 90, label: "B" }] }} />);
    expect(container.querySelectorAll('[data-debug-mark="next"]').length).toBe(2);
    expect(container.querySelector('[data-debug-mark="pair"]')!.textContent).toBe("B");
    expect(container.querySelector("[data-debug-arrow] line")).toBeTruthy();
  });
  it("draws no arrow when a square is missing", () => {
    document.body.innerHTML = '<div class="board"><button data-drop="6"></button></div>';
    const { container } = render(<DebugOverlay answer={{ text: "", arrow: { from: 6, to: 21 }, marks: [] }} />);
    expect(container.querySelector("[data-debug-arrow]")).toBeNull();
  });
});
