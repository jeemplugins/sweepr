// Copyright (c) 2026 Jassim T Mohammad (Jeem Plugins). All rights reserved.
// SPDX-License-Identifier: LicenseRef-Sweepr-SAL-1.0

import { api } from "../api";
import type { View } from "../ctx";
import { bytes, clear, h, meter } from "../dom";

export const dashboard: View = {
  id: "dashboard",
  label: "Overview",
  icon: "◎",
  enabled: () => true,
  async render(root, ctx) {
    clear(root, h("p", { class: "muted" }, "Reading system information…"));
    let info;
    try {
      info = await api.systemInfo();
    } catch (e) {
      clear(root, h("div", { class: "notice error" }, `Couldn't read system information: ${(e as Error).message}`));
      return;
    }
    const cards = h("div", { class: "cards" });

    const sys = h("section", { class: "card" }, h("h2", {}, "This device"));
    const dl = h("dl", { class: "facts" });
    for (const [k, v] of [["System", info.os], ["Name", info.host], ["Processor", info.cpu ? `${info.cpu} · ${info.cores} cores` : "—"]] as const) {
      dl.append(h("dt", {}, k), h("dd", {}, v || "—"));
    }
    sys.append(dl);
    cards.append(sys);

    if (info.memTotal > 0) {
      cards.append(
        h("section", { class: "card" },
          h("h2", {}, "Memory"),
          meter(info.memUsed, info.memTotal, "Memory in use"),
          h("p", { class: "muted" }, `${bytes(info.memUsed)} of ${bytes(info.memTotal)} in use`),
          h("p", { class: "hint" }, "Your system manages memory on its own. To free more, close apps you're not using.")),
      );
    }

    const disks = h("section", { class: "card wide" }, h("h2", {}, "Storage"));
    if (!info.disks.length) disks.append(h("p", { class: "muted" }, "No drives reported."));
    for (const d of info.disks) {
      const used = d.total - d.available;
      disks.append(
        h("div", { class: "disk" },
          h("div", { class: "disk-head" }, h("strong", {}, d.mount || d.name), h("span", { class: "muted" }, `${bytes(d.available)} free of ${bytes(d.total)}`)),
          meter(used, d.total, `${d.mount || d.name} used space`)),
      );
    }
    cards.append(disks);

    const actions = h("section", { class: "card wide cta" },
      h("div", {}, h("h2", {}, "Free up space"), h("p", { class: "muted" }, "Find temporary files, caches and leftovers. You review everything before anything is removed.")),
      h("button", { class: "primary", onclick: () => ctx.go("junk") }, "Scan for junk"));
    root.replaceChildren(actions, cards);
  },
};
