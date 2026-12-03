// The first screen: create a closet on this device, unlock it, add this device to an existing
// closet, or start from a backup (including a 0.1.0 export). No account is needed.
import { useEffect, useState } from "react";
import { Shirt, Lock, Plus, Smartphone, Upload } from "lucide-react";
import { core, call } from "./core/client";
import { createCloset, hasCloset, needsPassphrase, unlock } from "./session";
import { savedCloset } from "./core/keys";
import { checkPairing, finishPairing, fingerprintOf, startPairing, syncState } from "./sync";

export function Strength({ value }: { value: string }) {
  const [s, setS] = useState<any>(null);
  useEffect(() => {
    if (!value) return setS(null);
    const t = setTimeout(() => core("strength", value).then(setS).catch(() => {}), 200);
    return () => clearTimeout(t);
  }, [value]);
  if (!s) return null;
  const words = ["Very weak", "Weak", "Fair", "Strong", "Very strong"];
  return (
    <p className={"hint strength strength-" + s.score} aria-live="polite">
      <meter min={0} max={4} value={s.score} aria-label="Passphrase strength" /> {words[s.score]}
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
  const [server, setServer] = useState(() => syncState().server || location.origin),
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
        <input type="checkbox" checked={usePass} onChange={(e) => setUsePass(e.target.checked)} /> Lock this closet with a passphrase on this device
      </label>
      {usePass && (
        <>
          <label>
            Passphrase
            <input type="password" autoComplete="new-password" minLength={12} required value={pass} onChange={(e) => setPass(e.target.value)} />
          </label>
          <Strength value={pass} />
          <p className="hint">You'll type it each time you open the app here. It can't be recovered; keep a backup.</p>
        </>
      )}
    </>
  );

  return (
    <div className="auth-page">
      <section className="auth-card" aria-labelledby="start-title">
        <span className="brand-mark large">
          <Shirt size={30} />
        </span>
        <h1 id="start-title">FashionablyQuick</h1>
        {error && (
          <p className="inline-error" role="alert">
            {error}
          </p>
        )}
        {mode === "loading" && <p>Opening…</p>}
        {mode === "unlock" && (
          <form onSubmit={(e) => (e.preventDefault(), run(async () => (await unlock(pass), onReady())))}>
            <p>Your closet on this device is locked.</p>
            <label>
              Passphrase
              <input type="password" autoFocus autoComplete="current-password" value={pass} onChange={(e) => setPass(e.target.value)} />
            </label>
            <button className="button primary" disabled={busy}>
              <Lock size={16} /> {busy ? "Unlocking…" : "Unlock"}
            </button>
          </form>
        )}
        {mode === "choose" && (
          <div className="start-options">
            <p>Your closet stays on this device, encrypted. No account needed.</p>
            <button className="button primary" onClick={() => setMode("create")}>
              <Plus size={16} /> Start a new closet
            </button>
            <button className="button secondary" onClick={() => setMode("pair")}>
              <Smartphone size={16} /> Add this device to my closet
            </button>
            <button className="button secondary" onClick={() => setMode("restore")}>
              <Upload size={16} /> Start from a backup or 0.1.0 export
            </button>
          </div>
        )}
        {(mode === "create" || mode === "restore") && (
          <form
            onSubmit={(e) => {
              e.preventDefault();
              const file = (e.currentTarget.elements.namedItem("file") as HTMLInputElement | null)?.files?.[0];
              const filePass = (e.currentTarget.elements.namedItem("filePass") as HTMLInputElement | null)?.value || undefined;
              run(async () => {
                if (usePass && pass.length < 12) throw new Error("Use a passphrase of at least 12 characters.");
                if (mode === "restore" && !file) throw new Error("Choose a backup file.");
                await createCloset(name.trim() || "This device", usePass ? pass : undefined);
                if (file) await call("restoreFrom", filePass, "apply", undefined, new Uint8Array(await file.arrayBuffer()));
                onReady();
              });
            }}
          >
            <label>
              Name for this device
              <input value={name} maxLength={80} required onChange={(e) => setName(e.target.value)} />
            </label>
            {mode === "restore" && (
              <>
                <label>
                  Backup file (.fqbackup, or a 0.1.0 .json / .json.gz export)
                  <input name="file" type="file" accept=".fqbackup,.json,.gz,application/json,application/gzip,application/octet-stream" required />
                </label>
                <label>
                  The backup's passphrase (if it has one)
                  <input name="filePass" type="password" autoComplete="off" />
                </label>
              </>
            )}
            {passField}
            <div className="button-row">
              <button className="button primary" disabled={busy}>
                {busy ? "Working…" : mode === "restore" ? "Restore into a new closet" : "Create closet"}
              </button>
              <button type="button" className="text-button" onClick={() => setMode("choose")}>
                Back
              </button>
            </div>
          </form>
        )}
        {mode === "pair" && !pairing && (
          <form onSubmit={(e) => (e.preventDefault(), run(async () => setPairing(await startPairing(server, name.trim() || "This device", usePass ? pass : undefined))))}>
            <p>On a device that already has your closet, open Settings → Sync & devices → Add a device.</p>
            <label>
              Server address
              <input type="url" required value={server} onChange={(e) => setServer(e.target.value)} />
            </label>
            <label>
              Name for this device
              <input value={name} maxLength={80} required onChange={(e) => setName(e.target.value)} />
            </label>
            {passField}
            <div className="button-row">
              <button className="button primary" disabled={busy}>
                Show my pairing code
              </button>
              <button type="button" className="text-button" onClick={() => setMode("choose")}>
                Back
              </button>
            </div>
          </form>
        )}
        {mode === "pair" && pairing && !found && (
          <div>
            <p>Enter this pairing code on your other device:</p>
            <textarea className="pairing-code" readOnly rows={5} value={pairing.code} onFocus={(e) => e.currentTarget.select()} />
            <button className="button secondary" onClick={() => navigator.clipboard.writeText(pairing.code)}>
              Copy code
            </button>
            <p>
              This device's fingerprint: <code>{pairing.fingerprint}</code>
            </p>
            {usePass && (
              <label>
                Passphrase (to finish pairing)
                <input type="password" value={pass} onChange={(e) => setPass(e.target.value)} />
              </label>
            )}
            <p className="hint" aria-live="polite">
              Waiting for the invitation…
            </p>
          </div>
        )}
        {mode === "pair" && found && (
          <div>
            <p>
              Your other device's fingerprint should read <code>{inviterPrint}</code>. Check that it matches what that device shows, then join.
            </p>
            <button className="button primary" disabled={busy} onClick={() => run(async () => (await finishPairing(found, usePass ? pass : undefined), onReady()))}>
              {busy ? "Joining…" : "It matches: join this closet"}
            </button>
          </div>
        )}
      </section>
    </div>
  );
}

function guessDeviceName() {
  const ua = navigator.userAgent;
  const os = /iPhone|iPad/.test(ua) ? "iPhone or iPad" : /Android/.test(ua) ? "Android" : /Mac/.test(ua) ? "Mac" : /Windows/.test(ua) ? "Windows" : /Linux/.test(ua) ? "Linux" : "This device";
  return `${os} browser`;
}
