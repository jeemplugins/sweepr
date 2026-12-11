// Copyright (c) 2026 Jassim T Mohammad (Jeem Plugins). All rights reserved.
// SPDX-License-Identifier: LicenseRef-Sweepr-SAL-1.0

import { api, confirmAction, pickFiles, type StartupItem } from "../api";
import { type View, emptyState, reportBox, summarize } from "../ctx";
import { clear, h, splitPath } from "../dom";

export const startup: View = {
  id: "startup",
  label: "Startup Apps",
  icon: "⏻",
  enabled: (c) => c.startup,
  async render(root, ctx) {
    const body = h("div");
    root.replaceChildren(h("p", { class: "muted" }, "Apps that open when you sign in. Turning one off doesn't uninstall it, and you can turn it back on any time."), body);
    clear(body, h("p", { class: "muted" }, "Loading…"));
    let items: StartupItem[];
    try {
      items = await api.listStartup();
    } catch (e) {
      clear(body, h("div", { class: "notice error" }, (e as Error).message));
      return;
    }
    if (!items.length) return emptyState(body, "No startup apps", "Nothing is set to open when you sign in.");
    const list = h("ul", { class: "list", "aria-label": "Startup apps" });
    for (const item of items) {
      const sw = h("button", { class: "switch", role: "switch", "aria-checked": String(item.enabled), "aria-label": `Open ${item.name} at sign-in` }, h("span", { class: "knob" }));
      sw.addEventListener("click", async () => {
        const next = sw.getAttribute("aria-checked") !== "true";
        sw.disabled = true;
        try {
          await api.setStartupEnabled(item.id, next);
          sw.setAttribute("aria-checked", String(next));
          ctx.status(`${item.name} will ${next ? "" : "no longer "}open at sign-in${ctx.caps.platform === "macos" ? " (from your next login)" : ""}.`, "success");
        } catch (e) {
          const why = (e as Error).message.replace(/\.?$/, ".");
          ctx.status(`Couldn't change ${item.name}. ${why} Try again, or run Sweepr as administrator for items that apply to all users.`, "error");
        } finally {
          sw.disabled = false;
        }
      });
      list.append(h("li", { class: "row" },
        h("span", { class: "grow" }, h("span", { class: "row-title" }, item.name), h("span", { class: "row-sub path", title: item.command }, item.command || "—")),
        h("span", { class: "badge" }, item.source), sw));
    }
    clear(body, list);
  },
};

export const shredder: View = {
  id: "shredder",
  label: "File Shredder",
  icon: "✂",
  enabled: (c) => c.shredder,
  render(root, ctx) {
    let files: string[] = [];
    const passes = h("select", { id: "passes" }, h("option", { value: "1" }, "Once (recommended)"), h("option", { value: "3" }, "3 times"));
    const pick = h("button", {}, "Choose files…");
    const go = h("button", { class: "danger", disabled: true }, "Shred files");
    const list = h("ul", { class: "list", "aria-label": "Files to shred" });
    const result = h("div");
    const show = () => {
      clear(list, ...files.map((p) => {
        const [dir, name] = splitPath(p);
        return h("li", { class: "row" }, h("span", { class: "grow" }, h("span", { class: "row-title" }, name), h("span", { class: "row-sub path" }, dir)));
      }));
      go.disabled = !files.length;
    };
    pick.addEventListener("click", async () => {
      try {
        files = await pickFiles();
        show();
      } catch (e) {
        ctx.status((e as Error).message, "error");
      }
    });
    go.addEventListener("click", async () => {
      const n = `${files.length} file${files.length === 1 ? "" : "s"}`;
      if (!(await confirmAction("Shredded files are overwritten and deleted. They can't be recovered, not even from the Trash.", `Shred ${n}?`, `Shred ${n}`))) return;
      const r = await ctx.run("Shredding…", () => api.shredFiles(files, Number(passes.value)));
      if (!r) return;
      const s = summarize(r, "Shredded");
      ctx.status(s.text, s.tone);
      files = [];
      show();
      clear(result, reportBox(r, "Shredded"));
    });
    root.replaceChildren(
      h("div", { class: "notice info" }, "Shredding overwrites a file before deleting it. On SSDs, phones and modern Mac/Linux file systems the drive may keep old copies anyway, so for full protection turn on disk encryption (BitLocker, FileVault, LUKS)."),
      h("div", { class: "toolbar wrap" }, pick, h("label", { class: "field", for: "passes" }, "Overwrite", passes), h("span", { class: "grow" }), go),
      result,
      list,
    );
  },
};
