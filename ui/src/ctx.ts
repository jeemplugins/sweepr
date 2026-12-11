// Copyright (c) 2026 Jassim T Mohammad (Jeem Plugins). All rights reserved.
// SPDX-License-Identifier: LicenseRef-Sweepr-SAL-1.0

import { api, type Capabilities, type CleanReport } from "./api";
import { bytes, clear, count, h } from "./dom";

export type Tone = "info" | "success" | "error";

export interface Ctx {
  caps: Capabilities;
  status(message: string, tone?: Tone): void;
  /** Runs a long task with a busy overlay and Cancel button. Returns undefined on error/cancel. */
  run<T>(label: string, task: () => Promise<T>): Promise<T | undefined>;
  go(view: string): void;
}

export interface View {
  id: string;
  label: string;
  icon: string;
  enabled(c: Capabilities): boolean;
  render(root: HTMLElement, ctx: Ctx): void | Promise<void>;
}

export function makeCtx(caps: Capabilities, go: (v: string) => void): Ctx {
  const statusEl = document.getElementById("status")!;
  const overlay = document.getElementById("busy")!;
  const busyLabel = document.getElementById("busy-label")!;
  const cancelBtn = document.getElementById("busy-cancel") as HTMLButtonElement;
  // While the busy dialog is open, everything behind it is inert, so Tab and
  // screen-reader browsing can't reach controls the overlay is covering.
  const app = document.querySelector<HTMLElement>(".app");
  let running = false;

  const requestCancel = () => {
    if (cancelBtn.disabled) return;
    cancelBtn.disabled = true;
    busyLabel.textContent = "Stopping…";
    void api.cancel();
  };
  cancelBtn.addEventListener("click", requestCancel);
  overlay.addEventListener("keydown", (e) => {
    if (e.key === "Escape") requestCancel();
  });

  const ctx: Ctx = {
    caps,
    go,
    status(message, tone = "info") {
      statusEl.className = `status ${tone}`;
      statusEl.textContent = message;
      // Restart the entrance animation so each new message is noticed.
      statusEl.style.animation = "none";
      void statusEl.offsetWidth;
      statusEl.style.animation = "";
    },
    async run(label, task) {
      if (running) {
        ctx.status("Another task is still running.", "error");
        return undefined;
      }
      running = true;
      const returnFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
      busyLabel.textContent = label;
      cancelBtn.disabled = false;
      overlay.hidden = false;
      if (app) app.inert = true;
      document.querySelector("main")?.setAttribute("aria-busy", "true");
      cancelBtn.focus();
      try {
        return await task();
      } catch (e) {
        const msg = e instanceof Error ? e.message : String(e);
        ctx.status(msg === "cancelled" ? "Stopped. Nothing else was changed." : msg, msg === "cancelled" ? "info" : "error");
        return undefined;
      } finally {
        running = false;
        overlay.hidden = true;
        if (app) app.inert = false;
        document.querySelector("main")?.removeAttribute("aria-busy");
        // The trigger may have been re-rendered; fall back to the page heading.
        (returnFocus?.isConnected ? returnFocus : document.getElementById("view-title"))?.focus();
      }
    },
  };
  return ctx;
}

/** Human summary of a destructive operation, shown in the status bar and on the page. */
export function summarize(r: CleanReport, verb = "Removed"): { text: string; tone: Tone } {
  const parts: string[] = [];
  if (r.stopped) parts.push("Stopped before finishing.");
  parts.push(`${verb} ${count(r.filesDeleted)} file${r.filesDeleted === 1 ? "" : "s"}${r.bytesFreed ? `, freed ${bytes(r.bytesFreed)}` : ""}.`);
  if (r.skipped) parts.push(`${count(r.skipped)} skipped because an app is using them or they belong to the system. That's normal.`);
  if (r.failed) parts.push(`${count(r.failed)} couldn't be removed. Open "Show problems" for details.`);
  const tone: Tone = r.failed && !r.filesDeleted ? "error" : r.stopped ? "info" : "success";
  return { text: parts.join(" "), tone };
}

export function reportBox(r: CleanReport, verb?: string): HTMLElement {
  const s = summarize(r, verb);
  const box = h("div", { class: `notice ${s.tone}`, role: "status" }, s.text);
  if (r.failures.length) {
    const list = h("ul", { class: "failures" });
    for (const f of r.failures) list.append(h("li", {}, f));
    box.append(h("details", {}, h("summary", {}, "Show problems"), list));
  }
  return box;
}

export function emptyState(root: HTMLElement, title: string, body: string, action?: HTMLElement) {
  clear(root, h("div", { class: "empty" }, h("p", { class: "empty-title" }, title), h("p", {}, body), action ?? null));
}
