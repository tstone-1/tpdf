/**
 * Checking for a new tpdf, and applying one.
 *
 * The application talks to the network in exactly one place and this is it.
 * `docs/THREAT-MODEL.md` §T9 carries what that costs and what bounds it; the
 * short version is that the payload's signature is checked against the public
 * key compiled into the binary *before* anything is unpacked, so the archive
 * parsers the plugin brings in never see bytes an attacker chose.
 *
 * ## Why this is notify-and-apply rather than silent
 *
 * Swapping the binary under somebody who has a document open is rude, and for a
 * viewer an update is never urgent. So a check reports, and the reader decides.
 * The check runs once per launch unless the reader disables it.
 *
 * ## Why the Tauri API is injected
 *
 * `@tauri-apps/plugin-updater` only answers inside a Tauri webview, so a module
 * that imported it directly could be tested for nothing but its type
 * signatures. The four states that actually matter --- a second check while one
 * is running, a check that fails, a download that reports progress, and a
 * download that never finishes --- are all reachable here with a fake, and each
 * of them is a way this turns into either a busy loop or a lie in the header.
 */

import { catalog } from "./i18n";

const TEXT = catalog({
  "en-US": {
    manualUpdates:
      "on Linux tpdf is updated by installing the new package from https://github.com/tstone-1/tpdf/releases",
    updateTo: (version: string) => `Update to ${version}`,
    downloading: "Downloading update",
    downloadingPercent: (percent: number) => `Downloading update — ${percent}%`,
    restartToFinish: "Restart to finish update",
    unsavedOne: (name: string) => `unsaved changes to ${name}`,
    unsavedMany: (count: number) => `unsaved changes in ${count} open documents`,
    restartTitle: "Restart tpdf",
    restartMessage: (what: string) => `Discard ${what} and restart to finish updating?`,
    restartOk: "Discard and restart",
    keepOpen: "Keep open",
    installTitle: "Install update",
    installMessage: (what: string) => `Installing closes tpdf. Discard ${what}?`,
    installOk: "Discard and install",
    checking: (version: string) => `tpdf ${version} — checking for updates`,
    latest: (version: string) => `tpdf ${version} is the latest version`,
    available: (version: string, newer: string) =>
      `tpdf ${version} — version ${newer} is available`,
    downloadingVersion: (newer: string) => `Downloading version ${newer}`,
    installed: (newer: string) => `Version ${newer} is installed — restart tpdf to finish`,
    failed: (version: string, reason: string) =>
      `tpdf ${version} — could not check for updates: ${reason}`,
    installFailed: (reason: string) =>
      `The update could not be installed: ${reason}. Your documents are still open. To try again, choose Check for updates.`,
  },
  "de-DE": {
    manualUpdates:
      "unter Linux wird tpdf aktualisiert, indem du das neue Paket von https://github.com/tstone-1/tpdf/releases installierst",
    updateTo: (version: string) => `Update auf ${version}`,
    downloading: "Update wird heruntergeladen",
    downloadingPercent: (percent: number) => `Update wird heruntergeladen – ${percent} %`,
    restartToFinish: "Neu starten, um das Update abzuschließen",
    unsavedOne: (name: string) => `die ungespeicherten Änderungen an ${name}`,
    unsavedMany: (count: number) =>
      `die ungespeicherten Änderungen in ${count} geöffneten Dokumenten`,
    restartTitle: "tpdf neu starten",
    restartMessage: (what: string) =>
      `Möchtest du ${what} verwerfen und neu starten, um das Update abzuschließen?`,
    restartOk: "Verwerfen und neu starten",
    keepOpen: "Geöffnet lassen",
    installTitle: "Update installieren",
    installMessage: (what: string) =>
      `Die Installation schließt tpdf. Möchtest du ${what} verwerfen?`,
    installOk: "Verwerfen und installieren",
    checking: (version: string) => `tpdf ${version} – Suche nach Updates`,
    latest: (version: string) => `tpdf ${version} ist die neueste Version`,
    available: (version: string, newer: string) =>
      `tpdf ${version} – Version ${newer} ist verfügbar`,
    downloadingVersion: (newer: string) => `Version ${newer} wird heruntergeladen`,
    installed: (newer: string) =>
      `Version ${newer} ist installiert – starte tpdf neu, um abzuschließen`,
    failed: (version: string, reason: string) =>
      `tpdf ${version} – Suche nach Updates fehlgeschlagen: ${reason}`,
    installFailed: (reason: string) =>
      `Das Update konnte nicht installiert werden: ${reason}. Deine Dokumente sind noch geöffnet. Um es erneut zu versuchen, wähle „Nach Updates suchen“.`,
  },
  "tr-TR": {
    manualUpdates:
      "Linux’ta tpdf, https://github.com/tstone-1/tpdf/releases adresindeki yeni paket kurularak güncellenir",
    updateTo: (version) => `Güncelle: ${version}`,
    downloading: "Güncelleme indiriliyor",
    downloadingPercent: (percent) => `Güncelleme indiriliyor — %${percent}`,
    restartToFinish: "Güncellemeyi bitirmek için yeniden başlat",
    unsavedOne: (name) => `kaydedilmemiş değişiklikler (${name})`,
    unsavedMany: (count) => `${count} açık belgedeki kaydedilmemiş değişiklikler`,
    restartTitle: "tpdf yeniden başlatılsın",
    restartMessage: (what) =>
      `Güncellemeyi bitirmek için yeniden başlatılırken şunlar silinsin mi: ${what}?`,
    restartOk: "Sil ve yeniden başlat",
    keepOpen: "Açık tut",
    installTitle: "Güncellemeyi yükle",
    installMessage: (what) => `Yükleme tpdf uygulamasını kapatır. Şunlar silinsin mi: ${what}?`,
    installOk: "Sil ve yükle",
    checking: (version) => `tpdf ${version} — güncellemeler denetleniyor`,
    latest: (version) => `tpdf ${version} en yeni sürüm`,
    available: (version, newer) => `tpdf ${version} — yeni sürüm var: ${newer}`,
    downloadingVersion: (newer) => `Sürüm indiriliyor: ${newer}`,
    installed: (newer) =>
      `Sürüm ${newer} yüklendi — bitirmek için tpdf uygulamasını yeniden başlatın`,
    failed: (version, reason) => `tpdf ${version} — güncellemeler denetlenemedi: ${reason}`,
    installFailed: (reason) =>
      `Güncelleme yüklenemedi: ${reason}. Belgeleriniz hâlâ açık. Yeniden denemek için “Güncellemeleri denetle” komutunu seçin.`,
  },
  "de-DE-formal": {
    manualUpdates:
      "unter Linux wird tpdf aktualisiert, indem Sie das neue Paket von https://github.com/tstone-1/tpdf/releases installieren",
    restartMessage: (what: string) =>
      `Möchten Sie ${what} verwerfen und neu starten, um das Update abzuschließen?`,
    installMessage: (what: string) =>
      `Die Installation schließt tpdf. Möchten Sie ${what} verwerfen?`,
    installed: (newer: string) =>
      `Version ${newer} ist installiert – starten Sie tpdf neu, um abzuschließen`,
    installFailed: (reason: string) =>
      `Das Update konnte nicht installiert werden: ${reason}. Ihre Dokumente sind noch geöffnet. Um es erneut zu versuchen, wählen Sie „Nach Updates suchen“.`,
  },
});

// linux-difference: updates
/** What a check says where tpdf does not update in place (Linux). */
export const MANUAL_UPDATES = TEXT().manualUpdates;

/** What the updater is doing, as the header shows it. */
export type UpdateState =
  | { kind: "idle" }
  | { kind: "checking" }
  /** Checked, and this is the newest there is. */
  | { kind: "current" }
  | { kind: "available"; version: string }
  | { kind: "downloading"; version: string; percent: number | null }
  /** Downloaded and applied; takes effect on relaunch. */
  | { kind: "ready"; version: string }
  | { kind: "failed"; message: string };

/** How a check that reached the network ended, as `note_update_check` takes it. */
export type CheckRecord = Extract<UpdateState, { kind: "current" | "available" | "failed" }>;

/** The progress events the plugin emits while downloading. */
export type DownloadEvent =
  | { event: "Started"; data: { contentLength?: number } }
  | { event: "Progress"; data: { chunkLength: number } }
  | { event: "Finished" };

/** One available update, as the plugin describes it. */
export interface UpdateHandle {
  version: string;
  downloadAndInstall(onEvent: (e: DownloadEvent) => void): Promise<void>;
}

/** The half of `@tauri-apps/plugin-updater` this module uses. */
export interface UpdaterApi {
  /** Resolves to the update, or null when the running version is newest. */
  check(): Promise<UpdateHandle | null>;
}

/**
 * How long a check may take before it counts as failed, in milliseconds.
 *
 * `tauri-plugin-updater` 2.14.1 sets no timeout of its own (`timeout: None` in
 * `UpdaterBuilder::new`), so a request that stalls never settles. The state
 * then stays `checking` for the rest of the session, and because {@link
 * Updates.check} returns early while busy, the reader's own *Check for updates*
 * does nothing either: one stalled launch check took away both. With a bound,
 * a stall becomes `failed` with the plugin's message, and asking again works.
 */
export const CHECK_TIMEOUT_MS = 30_000;

/**
 * How long a download may take, in milliseconds.
 *
 * It has to be given, not left out: the plugin copies the check's timeout onto
 * the update it returns and uses it for the download unless the download names
 * its own (`commands.rs`, `download_and_install`). Left out, a 30-second bound
 * meant for a small JSON file would end every download of the installer on a
 * slow line. An hour still ends a stalled download, which the plugin's default
 * of no bound did not.
 */
export const DOWNLOAD_TIMEOUT_MS = 60 * 60_000;

/** The two calls of `@tauri-apps/plugin-updater` {@link pluginUpdater} makes. */
export interface UpdaterPlugin {
  check: (options?: { timeout?: number }) => Promise<{
    version: string;
    downloadAndInstall(
      onEvent: (e: DownloadEvent) => void,
      options?: { timeout?: number },
    ): Promise<void>;
  } | null>;
}

/**
 * The plugin, reached through {@link UpdaterApi}, with both timeouts applied.
 *
 * Here rather than in `App.svelte`, which no test imports, so that the two
 * bounds are held by a test and not only by the line that passes them.
 */
export function pluginUpdater(load: () => Promise<UpdaterPlugin>): UpdaterApi {
  return {
    check: async () => {
      const { check } = await load();
      const found = await check({ timeout: CHECK_TIMEOUT_MS });
      if (!found) return null;
      return {
        version: found.version,
        downloadAndInstall: (onEvent) =>
          found.downloadAndInstall(onEvent, { timeout: DOWNLOAD_TIMEOUT_MS }),
      };
    },
  };
}

/**
 * Turns a byte count into a percentage, or `null` when there is no total.
 *
 * `null` rather than 0, and the difference is the whole point: a server that
 * sends no `Content-Length` leaves the total unknown, and a progress bar that
 * reads 0% forever is a worse answer than one that admits it cannot say. The
 * header shows a spinner-ish "downloading" for `null` and a number otherwise.
 */
export function percentOfDownload(received: number, total: number | null): number | null {
  if (total === null || total <= 0) return null;
  // Clamped because the sum of chunk lengths can overshoot a stale
  // `Content-Length`, and a header reading 103% looks like a defect in the
  // download rather than in the arithmetic.
  return Math.min(100, Math.max(0, Math.round((received / total) * 100)));
}

/**
 * Holds the update state, and refuses to run two operations at once.
 *
 * The in-flight guard is a field rather than a check on {@link state}, because
 * the states it must exclude are not the same shape: a second `check()` during
 * a download has to be refused too, and `downloading` is not `checking`. A
 * guard written as "only start if idle" would also refuse the perfectly
 * ordinary case of checking again after a previous check said `current`.
 */
export class Updates {
  #state: UpdateState = { kind: "idle" };
  #busy = false;
  #finishing = false;
  #handle: UpdateHandle | null = null;
  #onChange: (s: UpdateState) => void;
  #automatic = false;
  #launchChecked = false;
  /** The check in flight, so that a second caller is given its answer. */
  #checking: Promise<UpdateState> | null = null;

  /**
   * @param inApp Whether this platform updates in place. Linux does not: its
   *   packages are not in `latest.json` (`release.yml`), so a check there could
   *   only fail, on every launch. With `false` nothing here touches the network;
   *   the launch check does nothing and a manual one says where updates are.
   */
  constructor(
    private api: UpdaterApi,
    onChange: (s: UpdateState) => void = () => {},
    private storage: () => Pick<Storage, "getItem" | "setItem"> = () => window.localStorage,
    private inApp = true,
    private record: (outcome: CheckRecord, ms: number, launch: boolean) => void = () => {},
    private now: () => number = Date.now,
  ) {
    this.#onChange = onChange;
    try {
      const saved = this.storage().getItem("tpdf.automaticUpdates");
      // Missing means the existing default; unreadable or malformed means offline.
      this.#automatic = saved === null || saved === "true";
    } catch {
      /* A failed preference read must not enable network traffic. */
    }
  }

  get automatic(): boolean {
    return this.#automatic;
  }

  /** Disabling takes effect even if persistence fails; enabling requires a saved choice. */
  setAutomatic(enabled: boolean): void {
    if (!enabled) this.#automatic = false;
    this.storage().setItem("tpdf.automaticUpdates", String(enabled));
    this.#automatic = enabled;
  }

  /** Separate from the manual check, which always remains available. */
  async checkOnLaunch(): Promise<UpdateState> {
    if (this.#launchChecked) return this.#state;
    this.#launchChecked = true;
    return this.#automatic && this.inApp ? this.#check(true) : this.#state;
  }

  get state(): UpdateState {
    return this.#state;
  }

  /** Whether a check or a download is running right now. */
  get busy(): boolean {
    return this.#busy;
  }

  #set(next: UpdateState): void {
    this.#state = next;
    this.#onChange(next);
  }

  /**
   * Asks whether there is a newer version.
   *
   * Returns the state it settled on, so a caller can act without re-reading.
   * A check while something is already running starts no second request and
   * is not an error --- the launch check and a reader typing "check for
   * updates" can genuinely race, and neither is a mistake. While a check is in
   * flight the second caller is given that check's answer, not the `checking`
   * it would read now: the reader's command puts the returned state in the
   * status line, and a `checking` written there is replaced by nothing. While a
   * download runs, the state is returned as it is.
   */
  check(): Promise<UpdateState> {
    return this.#check(false);
  }

  /** Own the preflight and confirmation as well as the native operation. */
  async finish(step: FinishStep, ends: boolean, effects: FinishEffects): Promise<void> {
    if (this.#finishing) return;
    this.#finishing = true;
    try {
      await finishUpdate(step, this.#state, ends, effects);
    } finally {
      this.#finishing = false;
    }
  }

  #check(launch: boolean): Promise<UpdateState> {
    if (this.#checking) return this.#checking;
    if (this.#busy || this.#finishing || this.#state.kind === "ready")
      return Promise.resolve(this.#state);
    if (!this.inApp) {
      this.#set({ kind: "failed", message: MANUAL_UPDATES });
      return Promise.resolve(this.#state);
    }
    const running = this.#ask(launch).finally(() => {
      this.#checking = null;
    });
    this.#checking = running;
    return running;
  }

  async #ask(launch: boolean): Promise<UpdateState> {
    this.#busy = true;
    this.#set({ kind: "checking" });
    const started = this.now();
    try {
      const found = await this.api.check();
      this.#handle = found;
      this.#set(found ? { kind: "available", version: found.version } : { kind: "current" });
    } catch (e) {
      // A failed check is reported and then forgotten. Nothing retries it: the
      // reader can ask again from the palette, and a viewer that keeps dialling
      // out after being told no is the behaviour this whole file is trying not
      // to have.
      this.#handle = null;
      this.#set({ kind: "failed", message: String(e) });
    } finally {
      this.#busy = false;
    }
    const settled = this.#state;
    if (settled.kind === "current" || settled.kind === "available" || settled.kind === "failed") {
      // Written for every check that reached the network, so that a missing
      // offer can be told apart afterwards: the old file served, an error, or a
      // stall that ran into `CHECK_TIMEOUT_MS`. A failed write is not the
      // reader's problem and must not change the answer they get.
      try {
        this.record(settled, this.now() - started, launch);
      } catch {
        /* the log is a diagnostic, not part of the check */
      }
    }
    return this.#state;
  }

  /**
   * Downloads and applies the update found by the last {@link check}.
   *
   * Does nothing without one, which is not merely defensive: `available` is the
   * only state where a handle exists, and applying an update the reader was
   * never shown is exactly the silent swap this design rejects.
   */
  async install(): Promise<UpdateState> {
    const handle = this.#handle;
    if (this.#busy || !handle) return this.#state;
    this.#busy = true;
    let total: number | null = null;
    let received = 0;
    this.#set({ kind: "downloading", version: handle.version, percent: null });
    try {
      await handle.downloadAndInstall((e) => {
        if (e.event === "Started") {
          total = e.data.contentLength ?? null;
        } else if (e.event === "Progress") {
          received += e.data.chunkLength;
          this.#set({
            kind: "downloading",
            version: handle.version,
            percent: percentOfDownload(received, total),
          });
        }
        // `Finished` deliberately does not settle the state. The promise
        // resolving is what says the install completed, and those are different
        // moments: the event fires when the bytes have arrived, the promise when
        // they have been verified and written. Settling on the event would
        // report "ready" for an update that then failed its signature check.
      });
      this.#set({ kind: "ready", version: handle.version });
    } catch (e) {
      this.#set({ kind: "failed", message: String(e) });
    } finally {
      this.#busy = false;
    }
    return this.#state;
  }
}

/** What the header says, or `null` when it should show nothing. */
export function updateLabel(state: UpdateState): string | null {
  switch (state.kind) {
    case "idle":
    case "checking":
    case "current":
      // None of these are worth a word in a document viewer's header. A reader
      // who asked explicitly gets the answer from {@link updateNotice} instead,
      // which is what the palette command sets.
      //
      // That sentence was a promise with nothing behind it until 2026-08-19:
      // it said the palette answered, and "Check for updates" landed on
      // `current`, which returns null here, so pressing it did visibly nothing.
      // A comment describing a mechanism that does not exist reads exactly like
      // one describing a mechanism that does.
      return null;
    case "available":
      return TEXT().updateTo(state.version);
    case "downloading":
      return state.percent === null ? TEXT().downloading : TEXT().downloadingPercent(state.percent);
    case "ready":
      // The same words as the command that does it, deliberately: this is a
      // button now rather than a sign, and a reader who reads "Restart to
      // finish update" in the header and then types the same thing into the
      // palette must find one action rather than two names for it.
      //
      // It read `Update ready — restart to finish` until 26.9.17, beside a
      // button that was `disabled` in exactly this state. That is a label
      // promising something the control does not perform, which is the shape
      // `docs/TRAPS.md` keeps recording: the words were true of the *world* and
      // false of the thing they were printed on.
      return TEXT().restartToFinish;
    case "failed":
      return null;
  }
}

/**
 * Whether applying the update ends this process, which differs by platform.
 *
 * **Read off `tauri-plugin-updater` 2.11 rather than assumed, because the two
 * platforms are not symmetric and the asymmetry decides whether unsaved work is
 * at stake.**
 *
 * - **Windows**: `Update::install_inner` hands the MSI or the NSIS setup to
 *   `ShellExecuteW` and then calls `std::process::exit(0)`. So the install
 *   *is* the shutdown: `downloadAndInstall` never resolves, {@link
 *   UpdateState} never reaches `ready`, and whatever was open goes with the
 *   process. `restart_after_install` defaults to true, so the installer starts
 *   tpdf again afterwards.
 * - **macOS**: the same function unpacks the `.app.tar.gz`, moves the running
 *   bundle aside and renames the new one into its place. The process keeps
 *   running the code it already mapped, the promise resolves, and `ready` is
 *   where a reader lands. Nothing restarts on its own.
 *
 * The consequence that is easy to get backwards: on macOS the *install* costs
 * nothing and the *restart* is the step that ends things, while on Windows the
 * install is the only step there is. One flag, read once, rather than two
 * copies of that sentence in the two call sites.
 */
export function installEndsProcess(mac: boolean): boolean {
  return !mac;
}

/** Which half of the update a {@link finishUpdate} call is running. */
export type FinishStep = "install" | "restart";

/**
 * Whether `step` ends the process on this platform.
 *
 * {@link installEndsProcess} answers for the install, and only for it. A
 * restart ends the process on both platforms by definition, so the two are
 * joined here: reading the platform alone would take the unsaved-work question
 * away from every macOS restart, which is the one platform where the restart is
 * a step a reader presses at all.
 */
export function stepEndsProcess(step: FinishStep, mac: boolean): boolean {
  return step === "restart" || installEndsProcess(mac);
}

/**
 * The step the header's button runs in `state`: the restart once an update has
 * been installed, the install before that. Whether the state allows the step at
 * all is {@link finishUpdate}'s to say.
 */
export function stepFor(state: UpdateState): FinishStep {
  return state.kind === "ready" ? "restart" : "install";
}

/** What a reader is asked before a step that would discard their work. */
export interface FinishPrompt {
  title: string;
  message: string;
  okLabel: string;
  cancelLabel: string;
}

/**
 * What to ask before a step that ends the process, or `null` to just do it.
 *
 * Shaped after the dialog the close button already puts up, and that is the
 * point rather than a coincidence: a relaunch discards exactly what a quit
 * discards, so a reader must meet the same question with the same words. One
 * document is named, because a reader with one open knows which it is and a
 * count tells them less than the name does; several are counted, because a list
 * of names in a modal is a wall.
 */
export function finishPrompt(step: FinishStep, unsaved: string[]): FinishPrompt | null {
  if (unsaved.length === 0) return null;
  const [only] = unsaved;
  const what =
    only !== undefined && unsaved.length === 1
      ? TEXT().unsavedOne(only)
      : TEXT().unsavedMany(unsaved.length);
  return step === "restart"
    ? {
        title: TEXT().restartTitle,
        message: TEXT().restartMessage(what),
        okLabel: TEXT().restartOk,
        cancelLabel: TEXT().keepOpen,
      }
    : {
        title: TEXT().installTitle,
        message: TEXT().installMessage(what),
        okLabel: TEXT().installOk,
        cancelLabel: TEXT().keepOpen,
      };
}

/**
 * How a {@link finishUpdate} call ended.
 *
 * `withheld` and `cancelled` are kept apart although both mean "nothing
 * happened": the first is the state machine refusing a step that does not
 * belong in this state, the second is the reader saying no. A caller that
 * collapsed them could not tell a stuck update from a respected decision.
 */
export type FinishOutcome = "acted" | "cancelled" | "withheld" | "failed";

/** The shell's half: reading the tabs, asking, acting, reporting. */
export interface FinishEffects {
  /**
   * Names of the open documents with unsaved edits.
   *
   * Async because the caller has to settle pending edits first --- a popup
   * still open and an edit still in flight both change the answer, and reading
   * `dirty` before they land is reading it early.
   */
  unsaved(): Promise<string[]>;
  /** Block new pointer and keyboard input while existing drafts settle for an exit. */
  setSurfaceInert(inert: boolean): void;
  /** Asks the reader. `true` goes ahead. */
  confirm(prompt: FinishPrompt): Promise<boolean>;
  /**
   * Does the thing.
   *
   * It need not return: on success the process may already be gone. A rejection
   * is a failure the reader is told about; a resolution is success.
   */
  act(): Promise<void>;
  /** Reports a failure. */
  say(message: string): void;
  /**
   * Stops the reader editing any document, and returns what lets them again.
   *
   * Raised once the unsaved documents have been read, and held until the step
   * has either ended the process or come back. What was read is only true while
   * nothing can change it: a Windows install is the whole download, up to
   * {@link DOWNLOAD_TIMEOUT_MS}, and a note added while it runs is unsaved work
   * the question never saw, which the installer's exit then throws away.
   */
  hold(): () => void;
  /** Drain outstanding session writes before an action that exits. */
  settled(): Promise<void>;
}

/**
 * Runs one half of an update, asking first if work would be lost.
 *
 * **The gate is here rather than in the shell because a relaunch does not go
 * through the window's close handler.** `AppHandle::request_restart` sends
 * `ExitRequested` straight at the run-event loop with an explicit exit code; no
 * window is asked to close, so `onCloseRequested` --- which is where tpdf's
 * "discard unsaved changes in N documents" question lives --- never runs. A
 * button wired directly to `relaunch()` would therefore throw a reader's edits
 * away without a word, which is the one thing a viewer must not do with a
 * single press.
 *
 * The guard on {@link UpdateState} is part of the same job. `install` belongs
 * only to `available` and `restart` only to `ready`; a second press while a
 * confirm dialog is up, or a command reached from a menu one frame behind the
 * state, must do nothing rather than act twice.
 *
 * Cancelling changes no state at all --- which is what leaves the update ready
 * and the button still offered, so a reader who saves and comes back finds the
 * same thing waiting.
 *
 * The question is only as good as the answer to {@link FinishEffects.unsaved}
 * stays, so from that answer until the step comes back the reader cannot edit
 * ({@link FinishEffects.hold}). On Windows the install is the step and the
 * process ends inside it; on macOS the restart is, and the hold covers the
 * question and `relaunch()` alike.
 *
 * @param ends Whether this step ends the process; see {@link installEndsProcess}.
 *             When it does not, there is nothing to discard and nothing to ask.
 */
export async function finishUpdate(
  step: FinishStep,
  state: UpdateState,
  ends: boolean,
  effects: FinishEffects,
): Promise<FinishOutcome> {
  const wanted = step === "install" ? "available" : "ready";
  if (state.kind !== wanted) return "withheld";

  let release: (() => void) | undefined;
  try {
    if (ends) {
      effects.setSurfaceInert(true);
      const unsaved = await effects.unsaved();
      release = effects.hold();
      const prompt = finishPrompt(step, unsaved);
      if (prompt && !(await effects.confirm(prompt))) return "cancelled";
      await effects.settled();
    }
    await effects.act();
    return "acted";
  } catch (e) {
    effects.say(String(e));
    return "failed";
  } finally {
    release?.();
    if (ends) effects.setSurfaceInert(false);
  }
}

/**
 * What to tell a reader whose install came back as `state`, or `null` when it
 * did not fail.
 *
 * {@link updateLabel} says nothing for `failed`, which is right for a check
 * nobody asked for and wrong here: the reader pressed the button, watched
 * "Downloading update" and then saw the button go with no word, and the menu's
 * install item went with it. Until 26.11.10 that is what a failed download
 * looked like on Windows. The message names the command that tries again,
 * because the failed state offers nothing else to press.
 */
export function installFailure(state: UpdateState): string | null {
  return state.kind === "failed" ? TEXT().installFailed(state.message) : null;
}

/**
 * What to tell a reader who asked, in so many words.
 *
 * Separate from {@link updateLabel} because the two answer different questions.
 * That one decides what the header shows on its own initiative, where silence is
 * the right answer for every state but three --- an element arriving unbidden
 * moves what somebody is aiming at. This one answers a question that was asked,
 * where silence is never the right answer: a command that appears to do nothing
 * is indistinguishable from one that is broken.
 *
 * `version` is the running version rather than anything the updater reports, so
 * the answer to "which one am I on" does not depend on a network call having
 * succeeded --- which is the case a reader is most likely to be asking in.
 */
export function updateNotice(state: UpdateState, version: string): string {
  switch (state.kind) {
    case "idle":
    case "checking":
      return TEXT().checking(version);
    case "current":
      return TEXT().latest(version);
    case "available":
      return TEXT().available(version, state.version);
    case "downloading":
      return TEXT().downloadingVersion(state.version);
    case "ready":
      // "installed", not "ready": the bytes are already on disk under the
      // running process, and the only thing outstanding is the restart. A
      // reader who reads "ready" reasonably asks what is left to download.
      return TEXT().installed(state.version);
    case "failed":
      // The version still leads, because the reader asked two questions with one
      // press and only one of them failed.
      return TEXT().failed(version, state.message);
  }
}
