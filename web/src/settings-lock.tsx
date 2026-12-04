// Settings → Data → Device lock: how the closet's key is protected on this device.
import { useEffect, useState } from "react";
import { Fingerprint, KeyRound } from "lucide-react";
import { t } from "./i18n";
import { biometricAvailable, masterKey, savedCloset, setBiometric, setPassphrase } from "./core/keys";
import { native } from "./core/client";
import { Strength } from "./start";

export function LockSettings({ notify }: { notify: (s: string) => void }) {
  const [state, setState] = useState<{ passphrase: boolean; biometric: boolean }>({ passphrase: false, biometric: false }),
    [canBio, setCanBio] = useState(false),
    [current, setCurrent] = useState(""),
    [next, setNext] = useState(""),
    [repeat, setRepeat] = useState(""),
    [busy, setBusy] = useState(false);
  const refresh = async () => {
    const s = await savedCloset();
    setState({ passphrase: !!s?.passphrase, biometric: !!s?.biometric });
  };
  useEffect(() => {
    refresh();
    biometricAvailable().then(setCanBio);
  }, []);
  const act = async (f: () => Promise<void>, done: string) => {
    setBusy(true);
    try {
      await f();
      setCurrent("");
      setNext("");
      setRepeat("");
      await refresh();
      notify(done);
    } catch (e) {
      notify((e as Error).message);
    } finally {
      setBusy(false);
    }
  };
  const key = () => masterKey(state.passphrase ? current : undefined);
  return (
    <section className="settings-card">
      <h2>
        <KeyRound size={18} /> {t("lock-title")}
      </h2>
      <p className="muted">{state.passphrase ? t("lock-state-passphrase") : state.biometric ? t("lock-state-biometric") : native ? t("lock-state-keystore") : t("lock-state-browser")}</p>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          if (next && next !== repeat) return notify(t("lock-passphrases-differ"));
          act(async () => setPassphrase(await key(), next || undefined), next ? t("lock-passphrase-on") : t("lock-passphrase-off"));
        }}
      >
        {state.passphrase && (
          <label>
            {t("lock-current-passphrase")}
            <input type="password" required autoComplete="current-password" value={current} onChange={(e) => setCurrent(e.target.value)} />
          </label>
        )}
        <label>
          {state.passphrase ? t("lock-new-passphrase-or-empty") : t("lock-new-passphrase")}
          <input type="password" required={!state.passphrase} autoComplete="new-password" value={next} onChange={(e) => setNext(e.target.value)} />
        </label>
        {next && <Strength value={next} />}
        {next && (
          <label>
            {t("lock-repeat-passphrase")}
            <input type="password" required autoComplete="new-password" value={repeat} onChange={(e) => setRepeat(e.target.value)} />
          </label>
        )}
        <button className="button secondary" disabled={busy}>
          {state.passphrase && !next ? t("lock-remove-passphrase") : t("lock-set-passphrase")}
        </button>
      </form>
      {native && canBio && !state.passphrase && (
        <label className="check">
          <input
            type="checkbox"
            checked={state.biometric}
            disabled={busy}
            onChange={(e) => {
              const on = e.target.checked;
              act(async () => setBiometric(await key(), on), on ? t("lock-biometric-on") : t("lock-biometric-off"));
            }}
          />{" "}
          <Fingerprint size={16} /> {t("lock-biometric")}
        </label>
      )}
      {native && <p className="hint">{t("lock-biometric-help")}</p>}
    </section>
  );
}
