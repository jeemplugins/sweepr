// Copyright (c) 2026 Jassim T Mohammad (Jeem Plugins). All rights reserved.
// SPDX-License-Identifier: LicenseRef-Sweepr-SAL-1.0

import { api, confirmAction, type LicenseInfo } from "../api";
import type { Ctx, View } from "../ctx";
import { clear, h } from "../dom";

/** Freemius dates are "YYYY-MM-DD HH:MM:SS" in UTC. Shown in UTC so the date matches
 *  Freemius emails (23:59 UTC on the 31st is already the 1st in Kuwait). */
function fmtDate(s: string): string {
  const d = new Date(`${s.replace(" ", "T")}Z`);
  return Number.isNaN(d.getTime()) ? s : d.toLocaleDateString(undefined, { year: "numeric", month: "long", day: "numeric", timeZone: "UTC" });
}

/** Keeps the sidebar's PRO badge in step with the licence. */
export function showProBadge(info: LicenseInfo) {
  document.body.classList.toggle("is-pro", info.status.state === "pro");
}

export const pro: View = {
  id: "pro",
  label: "Sweepr Pro",
  icon: "★",
  enabled: () => true,
  async render(root, ctx) {
    clear(root, h("p", { class: "muted" }, "Checking your licence…"));
    let info: LicenseInfo;
    try {
      info = await api.licenseStatus();
    } catch (e) {
      clear(root, h("div", { class: "notice error" }, (e as Error).message));
      return;
    }
    draw(root, ctx, info);
  },
};

function draw(root: HTMLElement, ctx: Ctx, info: LicenseInfo) {
  showProBadge(info);
  const s = info.status;
  const redraw = (next: LicenseInfo) => draw(root, ctx, next);

  // Expired or cancelled licences renew the same key when possible, so the
  // customer keeps one licence instead of buying a second.
  const renewing = s.state !== "free" && info.canRenew;
  const buy = () =>
    h("button", { class: "primary", onclick: async () => {
      try {
        await (renewing ? api.openRenewal() : api.openCheckout());
        ctx.status("Checkout opened in your browser. Your licence key will arrive by email.", "info");
      } catch (e) {
        ctx.status((e as Error).message, "error");
      }
    } }, s.state === "expired" ? "Renew Sweepr Pro" : "Buy Sweepr Pro");

  const keyForm = (label: string) => {
    const input = h("input", { type: "text", id: "license-key", autocomplete: "off", spellcheck: false, placeholder: "sk_…", "aria-describedby": "license-help" });
    // Secondary whenever a Buy/Renew button is the main action on screen.
    const hasPurchase = info.canBuy || (s.state !== "free" && info.canRenew);
    const submit = h("button", { type: "submit", class: hasPurchase ? "" : "primary" }, "Activate");
    const form = h("form", { class: "license-form" },
      h("label", { for: "license-key", class: "row-title" }, label),
      h("div", { class: "toolbar" }, input, submit),
      h("p", { id: "license-help", class: "hint" }, "Paste the key from your purchase email. One licence works on up to 3 of your computers."));
    form.addEventListener("submit", async (ev) => {
      ev.preventDefault();
      const key = input.value.trim();
      if (!key) {
        ctx.status("Enter your licence key first.", "error");
        input.focus();
        return;
      }
      const next = await ctx.run("Activating your licence…", () => api.licenseActivate(key));
      if (!next) return;
      ctx.status(next.status.state === "pro" ? "Sweepr Pro is active on this computer. Thank you!" : "Licence saved, but it isn't active. See the details below.", next.status.state === "pro" ? "success" : "error");
      redraw(next);
    });
    return form;
  };

  const checkNow = () =>
    h("button", { onclick: async () => {
      const next = await ctx.run("Checking your licence…", () => api.licenseRefresh(true));
      if (!next) return;
      const st = next.status;
      ctx.status(st.state === "pro" && st.offline ? "Couldn't reach the licence server. Pro keeps working offline for now." : "Licence checked.", st.state === "pro" && st.offline ? "info" : "success");
      redraw(next);
    } }, "Check now");

  const remove = (label: string) =>
    h("button", { onclick: async () => {
      const msg = s.state === "pro"
        ? "Pro features stop working on this computer, and the activation becomes free to use on another one."
        : "This removes the saved licence key from this computer.";
      if (!(await confirmAction(msg, `${label}?`, label, "Keep it"))) return;
      const next = await ctx.run("Removing the licence…", () => api.licenseDeactivate());
      if (!next) return;
      ctx.status("Licence removed from this computer.", "success");
      redraw(next);
    } }, label);

  const card = (title: string, tone: string, ...body: (Node | string | null)[]) =>
    h("section", { class: `card license-card ${tone}` }, h("h2", {}, title), ...body);

  switch (s.state) {
    case "notConfigured":
      clear(root, card("Licensing isn't set up in this build", "",
        h("p", { class: "muted" }, "This copy of Sweepr was built without a Freemius product ID, so Pro can't be bought or activated here. Official downloads include it.")));
      return;

    case "free":
      clear(root,
        card("Upgrade to Sweepr Pro", "cta",
          h("p", {}, "Pro unlocks Sweepr's Pro features on up to 3 of your computers, with every 1.x update included. Pay once, no subscription."),
          info.canBuy ? h("div", { class: "toolbar" }, buy(), h("span", { class: "hint" }, "Opens secure checkout by Freemius in your browser.")) : null),
        card("Already bought Sweepr Pro?", "", keyForm("Licence key")));
      return;

    case "pro":
      clear(root,
        card("Sweepr Pro is active", "ok",
          h("dl", { class: "facts" },
            h("dt", {}, "Plan"), h("dd", {}, s.plan ?? "Pro"),
            h("dt", {}, "Licence"), h("dd", {}, s.expires ? `Active until ${fmtDate(s.expires)}` : "Lifetime"),
            h("dt", {}, "Key"), h("dd", {}, s.keyHint)),
          s.offline ? h("p", { class: "hint" }, "Sweepr couldn't reach the licence server last time it checked. Pro keeps working offline for up to 30 days.") : null,
          h("div", { class: "toolbar wrap" }, checkNow(), remove("Deactivate on this computer"))));
      return;

    case "expired":
      clear(root,
        card("Your Sweepr Pro licence has expired", "warn",
          h("p", {}, `It expired on ${fmtDate(s.expired)} (key ${s.keyHint}). Renew it to keep using Pro features.`),
          h("div", { class: "toolbar wrap" }, info.canBuy || info.canRenew ? buy() : null, checkNow(), remove("Remove licence"))),
        card("Have a different key?", "", keyForm("Licence key")));
      return;

    case "cancelled":
      clear(root,
        card("This licence isn't active anymore", "warn",
          h("p", {}, `The licence ${s.keyHint} was cancelled, refunded or deactivated from your account. If that's a mistake, contact jassim.mohammad@jeemplugins.com.`),
          h("div", { class: "toolbar wrap" }, info.canBuy ? buy() : null, remove("Remove licence"))),
        card("Have a different key?", "", keyForm("Licence key")));
      return;

    case "checkRequired":
      clear(root,
        card("Connect to the internet to confirm your licence", "warn",
          h("p", {}, `Sweepr hasn't been able to check your licence (${s.keyHint}) for over 30 days. Pro features come back as soon as it can.`),
          h("div", { class: "toolbar wrap" }, checkNow(), remove("Remove licence"))));
      return;
  }
}
