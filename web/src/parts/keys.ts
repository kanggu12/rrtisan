// Who a key is meant for: the page, or what has the keyboard.
let mouse = false;
addEventListener("pointerdown", () => (mouse = true), true);
addEventListener(
  "keydown",
  (e: KeyboardEvent) => {
    if (e.key === "Tab" || e.key.startsWith("Arrow")) mouse = false;
  },
  true,
);

// A button that was pressed with the mouse keeps the keyboard without anybody meaning it to: it gives it back.
export function free(e: KeyboardEvent): boolean {
  const el = e.target as HTMLElement;
  if (el.closest("input, textarea, [role=dialog], .drop")) return false;
  const b = el.closest<HTMLElement>("button");
  if (b && !mouse) return false;
  b?.blur();
  return true;
}
