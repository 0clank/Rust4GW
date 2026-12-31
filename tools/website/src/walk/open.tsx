// Opens a map on foot over the whole window, from any map in 3D. Everything for it is only loaded then.

import type { Start } from "./walk";

export async function openWalk(start: Start): Promise<void> {
  const [{ createRoot }, { Walk }] = await Promise.all([import("react-dom/client"), import("./walk")]);
  const box = document.createElement("div");
  box.className = "walk-window";
  box.setAttribute("role", "dialog");
  box.setAttribute("aria-label", "On foot");
  document.body.append(box);
  const root = createRoot(box);
  const last = document.activeElement as HTMLElement | null;
  const close = () => {
    root.unmount();
    box.remove();
    last?.focus?.();
  };
  root.render(<Walk start={start} close={close} />);
}
