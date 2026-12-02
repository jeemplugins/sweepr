// Copyright (c) 2026 Jassim T Mohammad (Jeem Plugins). All rights reserved.
// SPDX-License-Identifier: LicenseRef-Sweepr-SAL-1.0

import "./styles.css";
import { api, isTauri, type Capabilities } from "./api";
import { type View, makeCtx } from "./ctx";
import { h } from "./dom";
import { dashboard } from "./views/dashboard";
import { duplicates, largeFiles } from "./views/files";
import { junk } from "./views/junk";
import { pro, showProBadge } from "./views/pro";
import { shredder, startup } from "./views/tools";

const ALL: View[] = [dashboard, junk, largeFiles, duplicates, startup, shredder, pro];

async function boot() {
  let caps: Capabilities;
  try {
    caps = await api.capabilities();
  } catch {
    caps = { platform: "unknown", mobile: false, junk: true, largeFiles: true, duplicates: true, startup: false, shredder: false, trash: false };
  }
  const views = ALL.filter((v) => v.enabled(caps));
  const navList = document.getElementById("nav-list")!;
  const viewEl = document.getElementById("view")!;
  const title = document.getElementById("view-title")!;
  const buttons = new Map<string, HTMLButtonElement>();

  const go = (id: string, focus = true) => {
    const view = views.find((v) => v.id === id) ?? views[0]!;
    for (const [vid, b] of buttons) {
      if (vid === view.id) b.setAttribute("aria-current", "page");
      else b.removeAttribute("aria-current");
    }
    title.textContent = view.label;
    // Fresh container per visit so stale async renders can't write into a new view.
    const container = h("div", { class: "view-body" });
    viewEl.replaceChildren(container);
    ctx.status("");
    history.replaceState(null, "", `#${view.id}`);
    void view.render(container, ctx);
    if (focus) title.focus();
  };

  const ctx = makeCtx(caps, (id) => go(id));
  for (const v of views) {
    const b = h("button", { class: "nav-item", onclick: () => go(v.id) }, h("span", { class: "nav-icon", "aria-hidden": "true" }, v.icon), h("span", {}, v.label));
    buttons.set(v.id, b);
    navList.append(h("li", {}, b));
  }
  document.body.classList.toggle("mobile", caps.mobile);
  go(location.hash.slice(1) || "dashboard", false);
  // Re-check the licence in the background (at most daily); never blocks the UI.
  api.licenseRefresh(false).then(showProBadge).catch(() => {});
  if (!isTauri) ctx.status("Preview mode: showing sample data. Nothing on this computer is touched.", "info");
}

void boot();
