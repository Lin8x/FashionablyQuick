import { SectionTabs } from "./tabs";
import { useState } from "react";
import { AdminPanel } from "./admin";
import { DeviceManagement } from "./devices";
export function Management({ admin }: { admin: boolean }) {
  const [tab, setTab] = useState("users");
  const sections = [
    ["users", "Users & devices"],
    ...(admin
      ? [
          ["sharing", "Sharing"],
          ["access", "Management access"],
          ["create", "Add user"],
        ]
      : []),
  ];
  return (
    <div className="settings-workspace">
      <SectionTabs
        id="management"
        label="Management section"
        options={sections}
        value={tab}
        onChange={setTab}
      />
      <div
        role="tabpanel"
        id="management-panel"
        aria-labelledby={`management-tab-${tab}`}
      >
        {tab === "users" && <DeviceManagement key="security" />}
        {admin && tab === "access" && (
          <DeviceManagement key="delegation" mode="delegation" />
        )}
        {admin && tab === "sharing" && <AdminPanel section="sharing" />}
        {admin && tab === "create" && <AdminPanel section="create" />}
      </div>
    </div>
  );
}
