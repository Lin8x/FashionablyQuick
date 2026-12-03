// Settings → Sharing: let friends see chosen parts of your closet (read-only, end-to-end
// encrypted), accept what friends share with you, and look through it.
import { useEffect, useState } from "react";
import { Copy, Eye, Share2, Trash2, RefreshCw } from "lucide-react";
import { call } from "./core/client";
import { acceptInvite, declineInvite, onSync, shareInvites, syncNow, syncState } from "./sync";
import { view } from "./bytes";
import { t } from "./i18n";

function SharedPhoto({ shareId, photoId, alt }: { shareId: string; photoId: string; alt: string }) {
  const [url, setUrl] = useState("");
  useEffect(() => {
    let u = "";
    call<Uint8Array>("sharedPhoto", shareId, photoId)
      .then((b) => setUrl((u = URL.createObjectURL(new Blob([view(b)], { type: "image/png" })))))
      .catch(() => {});
    return () => URL.revokeObjectURL(u);
  }, [shareId, photoId]);
  return url ? <img src={url} alt={alt} loading="lazy" /> : null;
}

function SharedCloset({ id, name, onClose }: { id: string; name: string; onClose: () => void }) {
  const [snap, setSnap] = useState<any>(undefined);
  useEffect(() => {
    call("sharedSnapshot", id).then(setSnap);
  }, [id]);
  return (
    <section className="settings-card" aria-labelledby={"shared-" + id}>
      <h2 id={"shared-" + id}>{name}</h2>
      <p className="muted">{t("sharing-view-only")}</p>
      {snap === null && <p>{t("sharing-not-arrived")}</p>}
      {snap && (
        <>
          <ul className="shared-grid">
            {snap.items.map((i: any) => {
              const photo = snap.photos.find((p: any) => p.itemId === i.id && p.variant === "cutout") || snap.photos.find((p: any) => p.itemId === i.id);
              return (
                <li key={i.id}>
                  {photo ? <SharedPhoto shareId={id} photoId={photo.id} alt={i.name} /> : <span className="swatch" style={{ background: i.color }} aria-hidden="true" />}
                  <span>{i.name}</span>
                </li>
              );
            })}
          </ul>
          {snap.outfits.length > 0 && (
            <>
              <h3>{t("sharing-outfits")}</h3>
              <ul className="plain-list">
                {snap.outfits.map((o: any) => (
                  <li key={o.id}>
                    <span>
                      <strong>{o.name}</strong> · {o.itemIds.map((x: string) => snap.items.find((i: any) => i.id === x)?.name).filter(Boolean).join(", ")}
                    </span>
                  </li>
                ))}
              </ul>
            </>
          )}
        </>
      )}
      <button className="button secondary" onClick={onClose}>
        {t("action-close")}
      </button>
    </section>
  );
}

export function SharingSettings({ notify }: { notify: (s: string) => void }) {
  const [identity, setIdentity] = useState<any>(null),
    [shares, setShares] = useState<any[]>([]),
    [received, setReceived] = useState<any[]>([]),
    [invites, setInvites] = useState(shareInvites()),
    [items, setItems] = useState<any[]>([]),
    [outfits, setOutfits] = useState<any[]>([]),
    [open, setOpen] = useState<{ id: string; name: string } | null>(null);
  const [name, setName] = useState(""),
    [codes, setCodes] = useState(""),
    [everything, setEverything] = useState(false),
    [chosenOutfits, setChosenOutfits] = useState<string[]>([]),
    [chosenItems, setChosenItems] = useState<string[]>([]),
    [busy, setBusy] = useState(false);
  const refresh = async () => {
    setIdentity(await call("identity"));
    setShares(await call("shares"));
    setReceived(await call("sharedWithMe"));
    setItems(await call("items"));
    setOutfits(await call("outfits"));
    setInvites(shareInvites());
  };
  useEffect(() => {
    refresh();
    return onSync(() => refresh());
  }, []);
  const act = async (f: () => Promise<unknown>, done?: string) => {
    setBusy(true);
    try {
      await f();
      if (syncState().enabled) await syncNow().catch(() => {});
      if (done) notify(done);
      await refresh();
    } catch (e) {
      notify((e as Error).message);
    } finally {
      setBusy(false);
    }
  };
  const myCode = identity ? btoa(String.fromCharCode(...identity.public)) : "";
  const toggle = (list: string[], set: (v: string[]) => void, id: string) => set(list.includes(id) ? list.filter((x) => x !== id) : [...list, id]);
  if (open) return <SharedCloset id={open.id} name={open.name} onClose={() => setOpen(null)} />;
  return (
    <div>
      {!syncState().enabled && <p className="inline-notice">{t("sharing-needs-sync")}</p>}
      <section className="settings-card">
        <h2>{t("sharing-my-code")}</h2>
        <p className="muted">{t("sharing-my-code-help")}</p>
        <textarea className="pairing-code" readOnly rows={4} value={myCode} aria-label={t("sharing-my-code")} onFocus={(e) => e.currentTarget.select()} />
        <div className="button-row">
          <button className="button secondary" onClick={() => navigator.clipboard.writeText(myCode).then(() => notify(t("copied")))}>
            <Copy size={16} /> {t("action-copy")}
          </button>
        </div>
        {identity && (
          <p className="hint">
            {t("fingerprint")}: <code>{identity.fingerprint}</code>
          </p>
        )}
      </section>

      {invites.length > 0 && (
        <section className="settings-card">
          <h2>{t("sharing-invitations")}</h2>
          <ul className="plain-list">
            {invites.map((i) => (
              <li key={i.mailboxId}>
                <span>
                  {t("sharing-invitation-from")} <code>{i.fingerprint}</code>
                  <br />
                  <small className="muted">{t("sharing-check-fingerprint")}</small>
                </span>
                <span className="button-row">
                  <button className="button primary small" disabled={busy} onClick={() => act(() => acceptInvite(i), t("sharing-accepted"))}>
                    {t("action-accept")}
                  </button>
                  <button className="text-button" onClick={() => (declineInvite(i), refresh())}>
                    {t("action-decline")}
                  </button>
                </span>
              </li>
            ))}
          </ul>
        </section>
      )}

      <section className="settings-card">
        <h2>{t("sharing-with-me")}</h2>
        {received.length === 0 ? (
          <p className="muted">{t("sharing-with-me-empty")}</p>
        ) : (
          <ul className="plain-list">
            {received.map((r) => (
              <li key={r.id}>
                <span>
                  <strong>{r.name}</strong> {r.sequence ? "" : `· ${t("sharing-waiting")}`}
                </span>
                <button className="text-button" onClick={() => setOpen({ id: r.id, name: r.name })}>
                  <Eye size={14} /> {t("action-view")}
                </button>
              </li>
            ))}
          </ul>
        )}
      </section>

      <section className="settings-card">
        <h2>{t("sharing-by-me")}</h2>
        {shares.filter((s) => !s.revoked).length === 0 && <p className="muted">{t("sharing-by-me-empty")}</p>}
        <ul className="plain-list">
          {shares
            .filter((s) => !s.revoked)
            .map((s) => (
              <li key={s.id}>
                <span>
                  <strong>{s.name}</strong> · {s.scope.type === "everything" ? t("sharing-everything") : t("sharing-selected-count", { outfits: s.scope.outfits.length, items: s.scope.items.length })}
                  <br />
                  <small className="muted">{s.friends.map((f: any) => f.fingerprint).join(" · ")}</small>
                </span>
                <span className="button-row">
                  <button className="icon-button" aria-label={t("sharing-update", { name: s.name })} onClick={() => act(() => call("publishShare", s.id), t("sharing-updated"))}>
                    <RefreshCw size={15} />
                  </button>
                  <button
                    className="icon-button"
                    aria-label={t("sharing-revoke", { name: s.name })}
                    onClick={() => confirm(t("sharing-revoke-confirm", { name: s.name })) && act(() => call("revokeShare", s.id), t("sharing-revoked"))}
                  >
                    <Trash2 size={15} />
                  </button>
                </span>
              </li>
            ))}
        </ul>
        <form
          onSubmit={(e) => {
            e.preventDefault();
            const list = codes.split(/\s+/).filter(Boolean);
            act(async () => {
              if (!list.length) throw new Error(t("sharing-need-code"));
              if (!everything && !chosenItems.length && !chosenOutfits.length) throw new Error(t("sharing-need-choice"));
              const scope = everything ? { type: "everything" } : { type: "selected", items: chosenItems, outfits: chosenOutfits };
              await call("createShare", name.trim() || t("sharing-default-name"), JSON.stringify(scope), JSON.stringify(list));
              setName("");
              setCodes("");
              setChosenItems([]);
              setChosenOutfits([]);
            }, t("sharing-created"));
          }}
        >
          <h3>{t("sharing-new")}</h3>
          <label>
            {t("sharing-name")}
            <input maxLength={80} value={name} onChange={(e) => setName(e.target.value)} placeholder={t("sharing-name-placeholder")} />
          </label>
          <label>
            {t("sharing-friend-codes")}
            <textarea required rows={3} value={codes} onChange={(e) => setCodes(e.target.value)} />
          </label>
          <label className="check">
            <input type="checkbox" checked={everything} onChange={(e) => setEverything(e.target.checked)} /> {t("sharing-share-everything")}
          </label>
          {!everything && (
            <fieldset className="share-choices">
              <legend>{t("sharing-choose")}</legend>
              {outfits.map((o) => (
                <label key={o.id} className="check">
                  <input type="checkbox" checked={chosenOutfits.includes(o.id)} onChange={() => toggle(chosenOutfits, setChosenOutfits, o.id)} /> {t("sharing-outfit-label", { name: o.name })}
                </label>
              ))}
              {items.map((i) => (
                <label key={i.id} className="check">
                  <input type="checkbox" checked={chosenItems.includes(i.id)} onChange={() => toggle(chosenItems, setChosenItems, i.id)} /> {i.name}
                </label>
              ))}
            </fieldset>
          )}
          <p className="hint">{t("sharing-never-shared")}</p>
          <button className="button primary" disabled={busy}>
            <Share2 size={16} /> {t("sharing-share")}
          </button>
        </form>
      </section>
    </div>
  );
}
