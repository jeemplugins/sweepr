// Copyright (c) 2026 Jassim T Mohammad (Jeem Plugins). All rights reserved.
// SPDX-License-Identifier: LicenseRef-Sweepr-SAL-1.0

// Typed bridge to the Rust commands. Outside Tauri (plain `npm run dev` in a
// browser) it falls back to demo data so the UI can be previewed and tested.

import { invoke } from "@tauri-apps/api/core";

export interface Capabilities {
  platform: string;
  mobile: boolean;
  junk: boolean;
  largeFiles: boolean;
  duplicates: boolean;
  startup: boolean;
  shredder: boolean;
  trash: boolean;
}
export interface DiskInfo { name: string; mount: string; total: number; available: number; removable: boolean }
export interface SystemInfo { os: string; host: string; cpu: string; cores: number; memTotal: number; memUsed: number; disks: DiskInfo[] }
export interface CategoryReport { id: string; name: string; group: string; description: string; files: number; bytes: number; unreadable: number; defaultSelected: boolean }
/** `stopped`: the user pressed Cancel part-way; the counts cover what happened before that. */
export interface CleanReport { filesDeleted: number; bytesFreed: number; skipped: number; failed: number; failures: string[]; stopped: boolean }
export interface FileEntry { path: string; bytes: number; modified: number | null }
export interface DupeGroup { hash: string; bytesEach: number; wasted: number; files: FileEntry[] }
export interface StartupItem { id: string; name: string; command: string; source: string; enabled: boolean }
export type DeleteMode = "trash" | "permanent";
export type LicenseStatus =
  | { state: "notConfigured" }
  | { state: "free" }
  | { state: "pro"; plan: string | null; expires: string | null; offline: boolean; keyHint: string }
  | { state: "expired"; plan: string | null; expired: string; keyHint: string }
  | { state: "cancelled"; keyHint: string }
  | { state: "checkRequired"; keyHint: string };
export interface LicenseInfo { status: LicenseStatus; canBuy: boolean; canRenew: boolean }

export const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/** Tauri rejects with the serialized CoreError (a string); normalize to Error. */
async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauri) return demo<T>(cmd, args);
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    throw new Error(typeof e === "string" ? e : e instanceof Error ? e.message : JSON.stringify(e));
  }
}

export const api = {
  capabilities: () => call<Capabilities>("capabilities"),
  systemInfo: () => call<SystemInfo>("system_info"),
  cancel: () => call<void>("cancel"),
  scanJunk: () => call<CategoryReport[]>("scan_junk"),
  cleanJunk: (ids: string[]) => call<CleanReport>("clean_junk", { ids }),
  findLarge: (root: string, minMb: number, limit: number, includeHidden: boolean) =>
    call<FileEntry[]>("find_large", { root, minMb, limit, includeHidden }),
  findDuplicates: (root: string, minKb: number, includeHidden: boolean) =>
    call<DupeGroup[]>("find_duplicates", { root, minKb, includeHidden }),
  deleteFiles: (root: string, paths: string[], mode: DeleteMode) => call<CleanReport>("delete_files", { root, paths, mode }),
  deleteDuplicates: (root: string, selections: { all: string[]; delete: string[] }[], mode: DeleteMode) =>
    call<CleanReport>("delete_duplicates", { root, selections, mode }),
  listStartup: () => call<StartupItem[]>("list_startup"),
  setStartupEnabled: (id: string, enabled: boolean) => call<void>("set_startup_enabled", { id, enabled }),
  shredFiles: (paths: string[], passes: number) => call<CleanReport>("shred_files", { paths, passes }),
  licenseStatus: () => call<LicenseInfo>("license_status"),
  licenseRefresh: (force: boolean) => call<LicenseInfo>("license_refresh", { force }),
  licenseActivate: (key: string) => call<LicenseInfo>("license_activate", { key }),
  licenseDeactivate: () => call<LicenseInfo>("license_deactivate"),
  openCheckout: () => call<void>("open_checkout"),
  openRenewal: () => call<void>("open_renewal"),
};

// ---------------------------------------------------------------- pickers

export async function pickFolder(): Promise<string | null> {
  if (!isTauri) return "/home/demo";
  const { open } = await import("@tauri-apps/plugin-dialog");
  const r = await open({ directory: true, multiple: false });
  return typeof r === "string" ? r : null;
}

export async function pickFiles(): Promise<string[]> {
  if (!isTauri) return ["/home/demo/old-tax-return.pdf", "/home/demo/passwords-backup.txt"];
  const { open } = await import("@tauri-apps/plugin-dialog");
  const r = await open({ directory: false, multiple: true });
  return Array.isArray(r) ? r : typeof r === "string" ? [r] : [];
}

/** Native confirm whose buttons name the action ("Move to Trash" / "Keep files"), never OK/Cancel. */
export async function confirmAction(message: string, title: string, okLabel: string, cancelLabel = "Keep files"): Promise<boolean> {
  if (!isTauri) return window.confirm(`${title}\n\n${message}`);
  const { ask } = await import("@tauri-apps/plugin-dialog");
  return ask(message, { title, kind: "warning", okLabel, cancelLabel });
}

// ------------------------------------------------------------------- demo

const MB = 1024 * 1024;
const now = Math.floor(Date.now() / 1000);
let demoLicense: LicenseStatus = { state: "free" };
let demoStartup: StartupItem[] = [
  { id: "xdg:dropbox.desktop", name: "Dropbox", command: "dropbox start -i", source: "Autostart (user)", enabled: true },
  { id: "xdg:zoom.desktop", name: "Zoom", command: "/opt/zoom/ZoomLauncher", source: "Autostart (user)", enabled: true },
  { id: "xdg:tracker.desktop", name: "File indexer", command: "/usr/libexec/tracker-miner-fs-3", source: "Autostart (system)", enabled: false },
];

function sleep(ms: number) {
  return new Promise((r) => setTimeout(r, ms));
}

async function demo<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  await sleep(cmd === "capabilities" ? 0 : 600);
  const ok = (bytes: number, files: number): CleanReport => ({ filesDeleted: files, bytesFreed: bytes, skipped: 3, failed: 0, failures: [], stopped: false });
  const out: Record<string, () => unknown> = {
    capabilities: () => ({ platform: "demo", mobile: false, junk: true, largeFiles: true, duplicates: true, startup: true, shredder: true, trash: true }),
    system_info: () => ({
      os: "Demo OS 1.0", host: "demo-laptop", cpu: "Demo CPU @ 3.2GHz", cores: 8, memTotal: 16384 * MB, memUsed: 9800 * MB,
      disks: [
        { name: "System", mount: "/", total: 512000 * MB, available: 61000 * MB, removable: false },
        { name: "USB", mount: "/media/usb", total: 64000 * MB, available: 50000 * MB, removable: true },
      ],
    }),
    cancel: () => undefined,
    scan_junk: () => [
      { id: "user-temp", name: "Temporary files", group: "System", description: "Files apps left in your temp folder (older than a day).", files: 1243, bytes: 812 * MB, unreadable: 4, defaultSelected: true },
      { id: "user-caches", name: "App caches", group: "System", description: "Caches apps rebuild on demand.", files: 9120, bytes: 2310 * MB, unreadable: 0, defaultSelected: true },
      { id: "trash", name: "Trash", group: "System", description: "Everything in the Trash.", files: 37, bytes: 640 * MB, unreadable: 0, defaultSelected: false },
      { id: "chrome-cache", name: "Google Chrome cache", group: "Browsers", description: "Close Chrome first. Logins and history are kept.", files: 5021, bytes: 455 * MB, unreadable: 0, defaultSelected: true },
      { id: "recent", name: "Recent files list", group: "Privacy", description: "The desktop's list of recently opened files.", files: 1, bytes: 0.2 * MB, unreadable: 0, defaultSelected: false },
    ],
    clean_junk: () => ok(3577 * MB, 15384),
    find_large: () => [
      { path: "/home/demo/Videos/wedding-raw.mov", bytes: 18400 * MB, modified: now - 86400 * 400 },
      { path: "/home/demo/Downloads/ubuntu-24.04.iso", bytes: 6100 * MB, modified: now - 86400 * 200 },
      { path: "/home/demo/VMs/win11.vdi", bytes: 42000 * MB, modified: now - 86400 * 30 },
    ].sort((a, b) => b.bytes - a.bytes),
    find_duplicates: () => [
      { hash: "a1", bytesEach: 240 * MB, wasted: 480 * MB, files: [
        { path: "/home/demo/Downloads/holiday.zip", bytes: 240 * MB, modified: now - 86400 * 90 },
        { path: "/home/demo/Desktop/holiday.zip", bytes: 240 * MB, modified: now - 86400 * 60 },
        { path: "/home/demo/Documents/holiday (1).zip", bytes: 240 * MB, modified: now - 86400 * 2 },
      ] },
      { hash: "b2", bytesEach: 4 * MB, wasted: 4 * MB, files: [
        { path: "/home/demo/Pictures/IMG_2041.jpg", bytes: 4 * MB, modified: now - 86400 * 700 },
        { path: "/home/demo/Pictures/Imported/IMG_2041.jpg", bytes: 4 * MB, modified: now - 86400 * 10 },
      ] },
    ],
    delete_files: () => ok(0, (args?.paths as string[]).length),
    delete_duplicates: () => ok(0, (args?.selections as { delete: string[] }[]).reduce((n, s) => n + s.delete.length, 0)),
    list_startup: () => demoStartup.map((s) => ({ ...s })),
    set_startup_enabled: () => {
      demoStartup = demoStartup.map((s) => (s.id === args?.id ? { ...s, enabled: Boolean(args?.enabled) } : s));
    },
    shred_files: () => ok(3 * MB, (args?.paths as string[]).length),
    license_status: () => ({ status: demoLicense, canBuy: true, canRenew: demoLicense.state !== "free" }),
    license_refresh: () => ({ status: demoLicense, canBuy: true, canRenew: demoLicense.state !== "free" }),
    license_activate: () => {
      const key = String(args?.key ?? "").trim();
      if (!key.startsWith("sk_")) throw new Error("License key not found. Check the key in your purchase email and try again.");
      demoLicense = { state: "pro", plan: "Pro", expires: null, offline: false, keyHint: `••••${key.slice(-4)}` };
      return { status: demoLicense, canBuy: true, canRenew: true };
    },
    license_deactivate: () => {
      demoLicense = { state: "free" };
      return { status: demoLicense, canBuy: true, canRenew: false };
    },
    open_renewal: () => {
      window.open("https://freemius.com", "_blank", "noopener");
    },
    open_checkout: () => {
      window.open("https://freemius.com", "_blank", "noopener");
    },
  };
  const f = out[cmd];
  if (!f) throw new Error(`demo: unknown command ${cmd}`);
  return f() as T;
}
