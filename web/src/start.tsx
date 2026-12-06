import { t } from "./i18n";
// The first screen: create a closet on this device, unlock it, add this device to an existing
// closet, or start from a backup (including a 0.1.0 export). No account is needed.
import { useEffect, useState } from "react";
import { Shirt, Lock, Plus, Smartphone, Upload } from "lucide-react";
import { core, call, native } from "./core/client";
import { createCloset, hasCloset, needsPassphrase, unlock } from "./session";
import { savedCloset } from "./core/keys";
import { checkPairing, defaultServer, finishPairing, fingerprintOf, startPairing, syncState } from "./sync";

export function Strength({ value }: { value: string }) {
  const [s, setS] = useState<any>(null);
  useEffect(() => {
    if (!value) return setS(null);
    const t = setTimeout(() => core("strength", value).then(setS).catch(() => {}), 200);
    return () => clearTimeout(t);
  }, [value]);
  if (!s) return null;
  const words = [0, 1, 2, 3, 4].map((n) => t("strength-" + n));
  return (
    <p className={"hint strength strength-" + s.score} aria-live="polite">
      <meter min={0} max={4} value={s.score} aria-label={t("start-passphrase-strength")} /> {words[s.score]}
      {s.warning ? ` · ${s.warning}` : ""}
      {!s.acceptable && s.suggestions?.[0] ? ` · ${s.suggestions[0]}` : ""}
    </p>
  );
}

export function Start({ onReady }: { onReady: () => void }) {
  const [mode, setMode] = useState<"loading" | "unlock" | "choose" | "create" | "pair" | "restore">("loading");
  const [name, setName] = useState(() => guessDeviceName());
  const [pass, setPass] = useState(""),
    [usePass, setUsePass] = useState(false),
    [error, setError] = useState(""),
    [busy, setBusy] = useState(false);
  const [server, setServer] = useState(() => syncState().server || defaultServer()),
    [pairing, setPairing] = useState<{ code: string; fingerprint: string } | null>(null),
    [found, setFound] = useState<any>(null),
    [inviterPrint, setInviterPrint] = useState("");

  useEffect(() => {
    (async () => {
      const saved = await savedCloset();
      if (saved?.pending) {
        setMode("pair");
        setUsePass(!!saved.passphrase);
        setPairing({ code: btoa(String.fromCharCode(...saved.pending.public)), fingerprint: saved.pending.fingerprint });
      } else if (await hasCloset()) {
        if (!(await needsPassphrase())) {
          try {
            await unlock();
            return onReady();
          } catch (e) {
            setError((e as Error).message);
          }
        }
        setMode("unlock");
      } else setMode("choose");
    })();
  }, []);

  useEffect(() => {
    if (mode !== "pair" || !pairing || found) return;
    const t = setInterval(async () => {
      try {
        const f = await checkPairing(usePass ? pass : undefined);
        if (f) {
          setFound(f);
          setInviterPrint(await fingerprintOf(f.inviterPublic));
        }
      } catch (e) {
        setError((e as Error).message);
      }
    }, 4000);
    return () => clearInterval(t);
  }, [mode, pairing, found, pass, usePass]);

  const run = async (f: () => Promise<void>) => {
    setBusy(true);
    setError("");
    try {
      await f();
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  };

  const passField = (
    <>
      <label className="check">
        <input type="checkbox" checked={usePass} onChange={(e) => setUsePass(e.target.checked)} /> {" "}{t("start-lock-this-closet-with-a")}</label>
      {usePass && (
        <>
          <label>
            {t("start-passphrase")}<input type="password" autoComplete="new-password" minLength={12} required value={pass} onChange={(e) => setPass(e.target.value)} />
          </label>
          <Strength value={pass} />
          <p className="hint">{t("start-you-ll-type-it-each")}</p>
        </>
      )}
    </>
  );

  return (
    <main className="auth-page">
      <section className="auth-card" aria-labelledby="start-title">
        <span className="brand-mark large">
          <Shirt size={30} />
        </span>
        <h1 id="start-title">{t("start-fashionablyquick")}</h1>
        {error && (
          <p className="inline-error" role="alert">
            {error}
          </p>
        )}
        {mode === "loading" && <p>{t("start-opening")}</p>}
        {mode === "unlock" && (
          <form onSubmit={(e) => (e.preventDefault(), run(async () => (await unlock(pass), onReady())))}>
            <p>{t("start-your-closet-on-this-device")}</p>
            <label>
              {t("start-passphrase")}<input type="password" autoFocus autoComplete="current-password" value={pass} onChange={(e) => setPass(e.target.value)} />
            </label>
            <button className="button primary" disabled={busy}>
              <Lock size={16} /> {busy ? t("start-unlocking") : t("start-unlock")}
            </button>
          </form>
        )}
        {mode === "choose" && (
          <div className="start-options">
            <p>{t("start-your-closet-stays-on-this")}</p>
            <button className="button primary" onClick={() => setMode("create")}>
              <Plus size={16} /> {" "}{t("start-start-a-new-closet")}</button>
            <button className="button secondary" onClick={() => setMode("pair")}>
              <Smartphone size={16} /> {" "}{t("start-add-this-device-to-my")}</button>
            <button className="button secondary" onClick={() => setMode("restore")}>
              <Upload size={16} /> {" "}{t("start-start-from-a-backup-or")}</button>
          </div>
        )}
        {(mode === "create" || mode === "restore") && (
          <form
            onSubmit={(e) => {
              e.preventDefault();
              const file = (e.currentTarget.elements.namedItem("file") as HTMLInputElement | null)?.files?.[0];
              const filePass = (e.currentTarget.elements.namedItem("filePass") as HTMLInputElement | null)?.value || undefined;
              run(async () => {
                if (usePass && pass.length < 12) throw new Error(t("start-use-a-passphrase-of-at"));
                if (mode === "restore" && !file) throw new Error(t("start-choose-a-backup-file"));
                await createCloset(name.trim() || t("device-default-name"), usePass ? pass : undefined);
                if (file) await call("restoreFrom", filePass, "apply", undefined, new Uint8Array(await file.arrayBuffer()));
                onReady();
              });
            }}
          >
            <label>
              {t("start-name-for-this-device")}<input value={name} maxLength={80} required onChange={(e) => setName(e.target.value)} />
            </label>
            {mode === "restore" && (
              <>
                <label>
                  {t("start-backup-file-fqbackup-or-a")}<input name="file" type="file" accept=".fqbackup,.json,.gz,application/json,application/gzip,application/octet-stream" required />
                </label>
                <label>
                  {t("start-the-backup-s-passphrase-if")}<input name="filePass" type="password" autoComplete="off" />
                </label>
              </>
            )}
            {passField}
            <div className="button-row">
              <button className="button primary" disabled={busy}>
                {busy ? t("start-working") : mode === "restore" ? t("start-restore-into-a-new-closet") : t("start-create-closet")}
              </button>
              <button type="button" className="text-button" onClick={() => setMode("choose")}>
                {t("start-back")}</button>
            </div>
          </form>
        )}
        {mode === "pair" && !pairing && (
          <form onSubmit={(e) => (e.preventDefault(), run(async () => setPairing(await startPairing(server, name.trim() || t("device-default-name"), usePass ? pass : undefined))))}>
            <p>{t("start-on-a-device-that-already")}</p>
            <label>
              {t("start-server-address")}<input type="url" required placeholder={t("sync-server-placeholder")} value={server} onChange={(e) => setServer(e.target.value)} />
            </label>
            <label>
              {t("start-name-for-this-device")}<input value={name} maxLength={80} required onChange={(e) => setName(e.target.value)} />
            </label>
            {passField}
            <div className="button-row">
              <button className="button primary" disabled={busy}>
                {t("start-show-my-pairing-code")}</button>
              <button type="button" className="text-button" onClick={() => setMode("choose")}>
                {t("start-back")}</button>
            </div>
          </form>
        )}
        {mode === "pair" && pairing && !found && (
          <div>
            <p>{t("start-enter-this-pairing-code-on")}</p>
            <textarea className="pairing-code" readOnly rows={5} value={pairing.code} onFocus={(e) => e.currentTarget.select()} />
            <div className="button-row">
              <button className="button secondary" onClick={() => navigator.clipboard.writeText(pairing.code)}>
                {t("start-copy-code")}</button>
              {"share" in navigator && (
                <button className="button secondary" onClick={() => navigator.share({ text: pairing.code }).catch(() => {})}>
                  {t("start-share-code")}</button>
              )}
            </div>
            <p>
              {t("start-this-device-s-fingerprint")}{" "}<code>{pairing.fingerprint}</code>
            </p>
            {usePass && (
              <label>
                {t("start-passphrase-to-finish-pairing")}<input type="password" value={pass} onChange={(e) => setPass(e.target.value)} />
              </label>
            )}
            <p className="hint" aria-live="polite">
              {t("start-waiting-for-the-invitation")}</p>
          </div>
        )}
        {mode === "pair" && found && (
          <div>
            <p>
              {t("start-compare-inviter")}</p>
            <p>
              <code className="fingerprint">{inviterPrint}</code>
            </p>
            <button className="button primary" disabled={busy} onClick={() => run(async () => (await finishPairing(found, usePass ? pass : undefined), onReady()))}>
              {busy ? t("start-joining") : t("start-it-matches-join-this-closet")}
            </button>
          </div>
        )}
      </section>
    </main>
  );
}

function guessDeviceName() {
  const ua = navigator.userAgent;
  const os = /iPhone|iPad/.test(ua) ? "iPhone/iPad" : /Android/.test(ua) ? "Android" : /Mac/.test(ua) ? "Mac" : /Windows/.test(ua) ? "Windows" : /Linux/.test(ua) ? "Linux" : ""; // i18n-ignore (product names)
  // The native apps are the device's app, not a browser on it.
  if (native) return os || t("device-default-name");
  return os ? t("device-browser-name", { os }) : t("device-default-name");
}
