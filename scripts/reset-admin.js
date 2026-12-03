// Host-operator recovery; requires direct access to the application data volume.
import { openStore } from "../apps/api/store.js";
import { passwordFields } from "../apps/api/accounts.js";
const store = openStore(process.env.DATA_DIR || "data");
try {
  const owner = store
    .accounts()
    .find(
      (u) =>
        u.role === "admin" &&
        u.username === (process.env.FQ_RESET_USER || "admin"),
    );
  if (!owner) throw new Error("Administrator not found. Set FQ_RESET_USER.");
  if (!process.env.FQ_NEW_PASSWORD) throw new Error("Set FQ_NEW_PASSWORD.");
  const fields = await passwordFields(process.env.FQ_NEW_PASSWORD);
  store.transaction(() => {
    store.saveAccount({ ...owner, ...fields });
    store.db.prepare("DELETE FROM sessions WHERE user_id=?").run(owner.id);
  });
  console.log(
    "Administrator password changed; sessions revoked. TOTP is unchanged.",
  );
} finally {
  store.db.close();
}
