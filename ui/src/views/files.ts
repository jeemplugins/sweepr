// Copyright (c) 2026 Jassim T Mohammad (Jeem Plugins). All rights reserved.
// SPDX-License-Identifier: LicenseRef-Sweepr-SAL-1.0

// Large Files and Duplicates share the folder picker, options and delete flow.

import { api, confirmAction, pickFolder, type DeleteMode, type DupeGroup, type FileEntry } from "../api";
import { type Ctx, type View, emptyState, reportBox, summarize } from "../ctx";
import { bytes, clear, date, h, splitPath } from "../dom";

function folderPicker(ctx: Ctx, onChange: (p: string) => void) {
  const label = h("span", { class: "path grow muted", title: "" }, "No folder chosen");
  const btn = h("button", {}, "Choose folder…");
  btn.addEventListener("click", async () => {
    try {
      const p = await pickFolder();
      if (!p) return;
      label.textContent = p;
      label.classList.remove("muted");
      label.title = p;
      onChange(p);
    } catch (e) {
      ctx.status((e as Error).message, "error");
    }
  });
  return h("div", { class: "picker" }, btn, label);
}

function numberField(id: string, text: string, value: number, min: number, max: number) {
  const input = h("input", { type: "number", id, value, min, max, inputmode: "numeric" });
  return { input, el: h("label", { class: "field", for: id }, text, input) };
}

function hiddenToggle(id: string) {
  const input = h("input", { type: "checkbox", id });
  return { input, el: h("label", { class: "check", for: id }, input, "Include hidden files and folders") };
}

function readNum(i: HTMLInputElement, fallback: number) {
  const n = Number(i.value);
  return Number.isFinite(n) && n >= 0 ? Math.floor(n) : fallback;
}

async function chooseMode(ctx: Ctx, n: number, size: number): Promise<DeleteMode | null> {
  const what = `${n} file${n === 1 ? "" : "s"} (${bytes(size)})`;
  if (ctx.caps.trash) {
    const bin = trashName(ctx);
    return (await confirmAction(`You can restore them from the ${bin} until you empty it.`, `Move ${what} to the ${bin}?`, `Move to ${bin}`)) ? "trash" : null;
  }
  return (await confirmAction("This can't be undone.", `Permanently delete ${what}?`, "Delete permanently")) ? "permanent" : null;
}

function trashName(ctx: Ctx) {
  return ctx.caps.platform === "windows" ? "Recycle Bin" : "Trash";
}

function removeLabel(ctx: Ctx) {
  return ctx.caps.trash ? `Move to ${trashName(ctx)}` : "Delete selected";
}

/** Name, folder, size and date. The name/folder cell is the checkbox's label, so the whole row text toggles it. */
function fileCells(f: FileEntry, boxId: string) {
  const [dir, name] = splitPath(f.path);
  return [
    h("label", { class: "grow file", for: boxId }, h("span", { class: "row-title" }, name), h("span", { class: "row-sub path", title: f.path }, dir)),
    h("span", { class: "size" }, bytes(f.bytes), h("span", { class: "row-sub" }, date(f.modified))),
  ];
}

// ----------------------------------------------------------------- Large

export const largeFiles: View = {
  id: "large",
  label: "Large Files",
  icon: "▤",
  enabled: (c) => c.largeFiles,
  render(root, ctx) {
    let folder = "";
    const minMb = numberField("large-min", "At least (MB)", 100, 1, 1_000_000);
    const hidden = hiddenToggle("large-hidden");
    const findBtn = h("button", { class: "primary", disabled: true }, "Find");
    const body = h("div");
    root.replaceChildren(
      h("div", { class: "toolbar wrap" }, folderPicker(ctx, (p) => { folder = p; findBtn.disabled = false; }), minMb.el, hidden.el, findBtn),
      body,
    );
    emptyState(body, "Choose a folder to search", "Your home folder is a good start. The search stays on one drive and never follows shortcuts.");

    const find = async (note?: HTMLElement) => {
      const files = await ctx.run("Looking for large files…", () => api.findLarge(folder, readNum(minMb.input, 100), 500, hidden.input.checked));
      if (!files) return;
      ctx.status(`Found ${files.length} file${files.length === 1 ? "" : "s"}.`, "success");
      if (!files.length) return emptyState(body, "No files over that size", "Try a lower minimum size or choose a different folder.", note);
      const selected = new Set<string>();
      const delBtn = h("button", { class: "danger", disabled: true }, removeLabel(ctx));
      const sel = h("strong", {}, "0 B");
      const update = () => {
        sel.textContent = bytes(files.filter((f) => selected.has(f.path)).reduce((n, f) => n + f.bytes, 0));
        delBtn.disabled = !selected.size;
      };
      const list = h("ul", { class: "list", "aria-label": "Large files" });
      files.forEach((f, i) => {
        const id = `lf-${i}`;
        const box = h("input", { type: "checkbox", id });
        box.addEventListener("change", () => { box.checked ? selected.add(f.path) : selected.delete(f.path); update(); });
        list.append(h("li", { class: "row" }, box, ...fileCells(f, id)));
      });
      delBtn.addEventListener("click", async () => {
        const paths = [...selected];
        const size = files.filter((f) => selected.has(f.path)).reduce((n, f) => n + f.bytes, 0);
        const mode = await chooseMode(ctx, paths.length, size);
        if (!mode) return;
        const r = await ctx.run("Removing…", () => api.deleteFiles(folder, paths, mode));
        if (!r) return;
        const s = summarize(r, mode === "trash" ? "Moved" : "Deleted");
        ctx.status(s.text, s.tone);
        await find(reportBox(r, mode === "trash" ? "Moved" : "Deleted"));
      });
      clear(body, note ?? null, list, h("div", { class: "footer-bar" }, h("span", { class: "grow" }, "Selected: ", sel), delBtn));
    };
    findBtn.addEventListener("click", () => void find());
  },
};

// ------------------------------------------------------------ Duplicates

export const duplicates: View = {
  id: "dupes",
  label: "Duplicates",
  icon: "⧉",
  enabled: (c) => c.duplicates,
  render(root, ctx) {
    let folder = "";
    const minKb = numberField("dup-min", "At least (KB)", 100, 1, 10_000_000);
    const hidden = hiddenToggle("dup-hidden");
    const findBtn = h("button", { class: "primary", disabled: true }, "Find");
    const body = h("div");
    root.replaceChildren(
      h("div", { class: "toolbar wrap" }, folderPicker(ctx, (p) => { folder = p; findBtn.disabled = false; }), minKb.el, hidden.el, findBtn),
      body,
    );
    emptyState(body, "Choose a folder to compare", "Files count as duplicates only when their contents are byte-for-byte identical. Names don't matter.");

    const find = async (note?: HTMLElement) => {
      const groups = await ctx.run("Comparing files…", () => api.findDuplicates(folder, readNum(minKb.input, 100), hidden.input.checked));
      if (!groups) return;
      const wasted = groups.reduce((n, g) => n + g.wasted, 0);
      ctx.status(groups.length ? `Found ${groups.length} ${groups.length === 1 ? "set" : "sets"} of duplicates. Removing the extra copies frees ${bytes(wasted)}.` : "No duplicates found.", "success");
      if (!groups.length) return emptyState(body, "No duplicates found", "Every file in this folder is unique. Try a lower minimum size to include smaller files.", note);
      render(groups, note);
    };

    function render(groups: DupeGroup[], note?: HTMLElement) {
      // Default: keep the oldest copy (most likely the original), select the rest.
      const del = groups.map((g) => {
        const oldest = [...g.files].sort((a, b) => (a.modified ?? Infinity) - (b.modified ?? Infinity))[0]!.path;
        return new Set(g.files.map((f) => f.path).filter((p) => p !== oldest));
      });
      const delBtn = h("button", { class: "danger" }, removeLabel(ctx));
      const sel = h("strong");
      const boxes: HTMLInputElement[][] = [];
      const update = () => {
        let n = 0;
        let size = 0;
        groups.forEach((g, gi) => {
          const set = del[gi]!;
          n += set.size;
          size += set.size * g.bytesEach;
          // Keep-one rule: the last unchecked box in a group is locked.
          boxes[gi]!.forEach((b) => { b.disabled = !b.checked && g.files.length - set.size === 1; });
        });
        sel.textContent = `${n} files, ${bytes(size)}`;
        delBtn.disabled = n === 0;
      };
      const list = h("div", { class: "groups" });
      groups.forEach((g, gi) => {
        const fs = h("fieldset", { class: "group" }, h("legend", {}, `${g.files.length} copies · ${bytes(g.bytesEach)} each`));
        boxes[gi] = [];
        g.files.forEach((f, fi) => {
          const id = `dg-${gi}-${fi}`;
          const box = h("input", { type: "checkbox", id, checked: del[gi]!.has(f.path), "aria-describedby": "dup-keep-hint" });
          box.addEventListener("change", () => { box.checked ? del[gi]!.add(f.path) : del[gi]!.delete(f.path); update(); });
          boxes[gi]!.push(box);
          fs.append(h("div", { class: "row" }, box, ...fileCells(f, id)));
        });
        list.append(fs);
      });
      delBtn.addEventListener("click", async () => {
        const selections = groups.map((g, gi) => ({ all: g.files.map((f) => f.path), delete: [...del[gi]!] })).filter((s) => s.delete.length);
        const n = selections.reduce((a, s) => a + s.delete.length, 0);
        const size = groups.reduce((a, g, gi) => a + del[gi]!.size * g.bytesEach, 0);
        const mode = await chooseMode(ctx, n, size);
        if (!mode) return;
        const r = await ctx.run("Removing duplicates…", () => api.deleteDuplicates(folder, selections, mode));
        if (!r) return;
        const s = summarize(r, mode === "trash" ? "Moved" : "Deleted");
        ctx.status(s.text, s.tone);
        await find(reportBox(r, mode === "trash" ? "Moved" : "Deleted"));
      });
      clear(body, note ?? null, h("p", { class: "hint", id: "dup-keep-hint" }, "Ticked copies are removed. The oldest copy in each set is kept by default, at least one copy is always kept, and every copy is checked again just before removal."), list,
        h("div", { class: "footer-bar" }, h("span", { class: "grow" }, "Selected: ", sel), delBtn));
      update();
    }
    findBtn.addEventListener("click", () => void find());
  },
};
