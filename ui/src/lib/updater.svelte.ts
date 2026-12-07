// In-app updates: checks GitHub's latest release (latest.json), downloads the signed
// installer, installs it and restarts. Checked shortly after start-up and from Settings.
import { getVersion } from "@tauri-apps/api/app";
import { relaunch } from "@tauri-apps/plugin-process";
import { check, type Update } from "@tauri-apps/plugin-updater";

type Phase = "idle" | "checking" | "available" | "none" | "downloading" | "installing" | "error";

export const updater = $state<{
  phase: Phase;
  current: string;
  version: string | null;
  notes: string | null;
  progress: number; // 0–1 while downloading
  error: string | null;
  dismissed: boolean;
}>({ phase: "idle", current: "", version: null, notes: null, progress: 0, error: null, dismissed: false });

let pending: Update | null = null;

export async function checkForUpdate(opts: { quiet?: boolean } = {}) {
  if (updater.phase === "checking" || updater.phase === "downloading" || updater.phase === "installing") return;
  updater.current ||= await getVersion().catch(() => "");
  updater.phase = "checking";
  updater.error = null;
  try {
    pending = await check();
    if (pending) {
      updater.phase = "available";
      updater.version = pending.version;
      updater.notes = pending.body ?? null;
      updater.dismissed = false;
    } else {
      updater.phase = "none";
    }
  } catch (e) {
    // Offline or no release reachable: stay quiet on the automatic check.
    updater.phase = opts.quiet ? "idle" : "error";
    const msg = String(e);
    updater.error = /release JSON|404|Not Found/i.test(msg)
      ? "no update information online yet (the GitHub release must be public and built with the updater)"
      : /network|dns|connect|timed out/i.test(msg)
        ? "you appear to be offline"
        : msg;
  }
}

export async function installUpdate() {
  if (!pending) return;
  let total = 0;
  let got = 0;
  updater.phase = "downloading";
  updater.progress = 0;
  try {
    await pending.downloadAndInstall((ev) => {
      if (ev.event === "Started") total = ev.data.contentLength ?? 0;
      else if (ev.event === "Progress") {
        got += ev.data.chunkLength;
        updater.progress = total ? got / total : 0;
      } else if (ev.event === "Finished") updater.phase = "installing";
    });
    await relaunch();
  } catch (e) {
    updater.phase = "error";
    updater.error = String(e);
  }
}
