const guides: Record<
  string,
  { title: string; steps: string[]; links: [string, string][] }
> = {
  s3: {
    title: "Amazon S3 setup",
    steps: [
      "Create a private bucket first. Copy its exact name and AWS region into this form.",
      "Create credentials restricted to your backup prefix: list the prefix and read/write its objects. The app does not create buckets or delete remote files. KMS-encrypted buckets may need extra key permissions.",
      "Enter the access key ID and secret access key. Save, test access, then upload a small backup and preview its import to check read/write permissions.",
    ],
    links: [
      [
        "AWS bucket guide",
        "https://docs.aws.amazon.com/AmazonS3/latest/userguide/creating-bucket.html",
      ],
      ["Rclone S3 setup & permissions", "https://rclone.org/s3/"],
      ["AWS pricing", "https://aws.amazon.com/s3/pricing/"],
    ],
  },
  drive: {
    title: "Google Drive setup",
    steps: [
      "Use rclone 1.76.0 on a trusted computer and run rclone config. Choose drive and leave custom client ID/secret blank. Use the default full read/write scope for the supported setup.",
      "Authorize the intended Google account. Copy the entire token JSON from your private rclone.conf, including access_token, refresh_token and expiry. Paste only that token, not the whole config file.",
      "Optionally copy root_folder_id. It chooses a starting folder; it does not restrict OAuth access. Read-only tokens cannot upload. App-created-files-only scopes can hide files uploaded by other tools.",
    ],
    links: [
      ["Rclone Drive guide & scopes", "https://rclone.org/drive/"],
      ["Headless authorization", "https://rclone.org/remote_setup/"],
    ],
  },
  onedrive: {
    title: "OneDrive setup",
    steps: [
      "Use rclone 1.76.0 on a trusted computer and run rclone config. Choose onedrive, leave custom client ID/secret blank, authorize the account and select the intended drive.",
      "Copy token (the full JSON including expiry), drive_id and drive_type from your private rclone.conf. Select the matching Personal, Business or Document library type here.",
      "Work/school tenants may need administrator consent. Custom OAuth apps, sovereign clouds and special SharePoint authentication are not supported by this form. Read-only authorization cannot upload.",
    ],
    links: [
      ["Rclone OneDrive guide", "https://rclone.org/onedrive/"],
      ["Headless authorization", "https://rclone.org/remote_setup/"],
    ],
  },
};
export function BackupProviderGuide({ provider }: { provider: string }) {
  const guide = guides[provider];
  if (!guide) return null;
  return (
    <details className="backup-provider-guide">
      <summary>{guide.title} · instructions & official guides</summary>
      <ol>
        {guide.steps.map((step) => (
          <li key={step}>{step}</li>
        ))}
      </ol>
      <p>
        {guide.links.map(([label, href]) => (
          <a key={href} href={href} target="_blank" rel="noreferrer">
            {label}
          </a>
        ))}
      </p>
      <p className="hint">
        Never share credentials or tokens in chat.
        {provider !== "s3" &&
          " Imported OAuth is supported; one-click sign-in is not yet available."}
      </p>
    </details>
  );
}
