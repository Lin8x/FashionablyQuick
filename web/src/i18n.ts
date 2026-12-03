// Every user-facing string comes from the Fluent catalogs in i18n/<locale>/: the core's
// messages (fashionablyquick.ftl, shared with every app) and the web app's (web.ftl).
// English is the only locale today and the fallback for any message a translation lacks.
import { FluentBundle, FluentResource, type FluentVariable } from "@fluent/bundle";
import core from "../../i18n/en/fashionablyquick.ftl?raw";
import web from "../../i18n/en/web.ftl?raw";

const catalogs: Record<string, string[]> = { en: [core, web] };

function bundle(locale: string) {
  // Bidi isolation marks only help right-to-left locales; in English they'd show up as
  // invisible characters in labels and copied text.
  const b = new FluentBundle(locale, { useIsolating: /^(ar|fa|he|ur)\b/.test(locale) });
  for (const src of catalogs[locale] || []) {
    const errors = b.addResource(new FluentResource(src));
    if (errors.length) console.warn(`i18n: ${errors.length} problem(s) in the ${locale} catalog`, errors);
  }
  return b;
}

const preferred = (navigator.languages || [navigator.language]).map((l) => l.toLowerCase().split("-")[0]).find((l) => l in catalogs) || "en";
const bundles = [bundle(preferred), ...(preferred === "en" ? [] : [bundle("en")])];

export const locale = preferred;

/** A message by ID, with optional arguments. A missing message shows its ID. */
export function t(id: string, args?: Record<string, FluentVariable>): string {
  for (const b of bundles) {
    const m = b.getMessage(id);
    if (m?.value) return b.formatPattern(m.value, args);
  }
  if (import.meta.env.DEV) console.warn("i18n: missing message", id);
  return id;
}
