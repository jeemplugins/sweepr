// Copyright (c) 2026 Jassim T Mohammad (Jeem Plugins). All rights reserved.
// SPDX-License-Identifier: LicenseRef-Sweepr-SAL-1.0

import { api, confirmAction, type CategoryReport } from "../api";
import { type View, emptyState, reportBox, summarize } from "../ctx";
import { bytes, clear, count, h } from "../dom";

export const junk: View = {
  id: "junk",
  label: "Junk Cleaner",
  icon: "✦",
  enabled: (c) => c.junk,
  render(root, ctx) {
    const scanBtn = h("button", { class: "primary" }, "Scan");
    const body = h("div");
    root.replaceChildren(
      h("div", { class: "toolbar" }, h("p", { class: "muted grow" }, "Only files are removed, never folders. Files changed in the last day are left alone because apps may still be using them."), scanBtn),
      body,
    );
    emptyState(body, "Ready when you are", "Scanning only looks. Nothing is removed until you review the results and confirm.");

    const scan = async (after?: HTMLElement) => {
      const cats = await ctx.run("Scanning for junk…", () => api.scanJunk());
      if (!cats) return;
      show(cats, after);
      if (after) return; // a rescan after cleaning keeps the clean summary in the status bar
      const found = cats.filter((c) => c.bytes > 0);
      const total = found.reduce((n, c) => n + c.bytes, 0);
      ctx.status(
        found.length ? `Scan finished. Found ${bytes(total)} in ${found.length} ${found.length === 1 ? "category" : "categories"}.` : "Scan finished. Nothing to clean.",
        "success",
      );
    };
    scanBtn.addEventListener("click", () => void scan());

    function show(cats: CategoryReport[], after?: HTMLElement) {
      if (!cats.length) {
        emptyState(body, "Nothing to clean here", "This device doesn't give apps access to any temporary-file locations.");
        return;
      }
      const selected = new Set(cats.filter((c) => c.defaultSelected && c.files > 0).map((c) => c.id));
      const totalEl = h("strong");
      const cleanBtn = h("button", { class: "primary" }, "Clean selected");
      const refresh = () => {
        const sum = cats.filter((c) => selected.has(c.id)).reduce((n, c) => n + c.bytes, 0);
        totalEl.textContent = bytes(sum);
        cleanBtn.disabled = selected.size === 0;
      };

      const groups = new Map<string, CategoryReport[]>();
      for (const c of cats) groups.set(c.group, [...(groups.get(c.group) ?? []), c]);
      const list = h("div", { class: "groups" });
      for (const [group, items] of groups) {
        const fs = h("fieldset", { class: "group" }, h("legend", {}, group));
        for (const c of items) {
          const id = `cat-${c.id}`;
          const box = h("input", { type: "checkbox", id, checked: selected.has(c.id), disabled: c.files === 0 });
          box.addEventListener("change", () => {
            if (box.checked) selected.add(c.id);
            else selected.delete(c.id);
            refresh();
          });
          fs.append(
            h("div", { class: "row" },
              box,
              h("label", { for: id, class: "grow" }, h("span", { class: "row-title" }, c.name), h("span", { class: "row-sub" }, c.description)),
              c.files
                ? h("span", { class: "size" }, bytes(c.bytes), h("span", { class: "row-sub" }, `${count(c.files)} ${c.files === 1 ? "file" : "files"}`))
                : h("span", { class: "size muted-size" }, "Nothing found")),
          );
        }
        list.append(fs);
      }

      cleanBtn.addEventListener("click", async () => {
        const ids = [...selected];
        const names = cats.filter((c) => selected.has(c.id)).map((c) => c.name).join(", ");
        if (!(await confirmAction(`This removes ${totalEl.textContent} from: ${names}. Apps rebuild these files when needed.\n\nClose your browsers first so their caches can be cleared.`, `Clean ${totalEl.textContent} of junk?`, `Clean ${totalEl.textContent}`))) return;
        const r = await ctx.run("Cleaning…", () => api.cleanJunk(ids));
        if (!r) return;
        const s = summarize(r);
        ctx.status(s.text, s.tone);
        await scan(reportBox(r));
      });

      clear(body, after ?? null, list, h("div", { class: "footer-bar" }, h("span", { class: "grow" }, "Selected: ", totalEl), cleanBtn));
      refresh();
    }
  },
};
