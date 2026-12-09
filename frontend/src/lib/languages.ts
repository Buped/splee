/**
 * The languages Splee writes in, in the order of LANGUAGES in backend/src/language.rs, whose tests check that every one is
 * here with its unsubscribe page text.
 */
export const LANGUAGES = [
  { code: "en", name: "English" },
  { code: "de", name: "German" },
  { code: "fr", name: "French" },
  { code: "es", name: "Spanish" },
  { code: "pt", name: "Portuguese" },
  { code: "it", name: "Italian" },
  { code: "nl", name: "Dutch" },
  { code: "sv", name: "Swedish" },
  { code: "nb", name: "Norwegian" },
  { code: "da", name: "Danish" },
  { code: "fi", name: "Finnish" },
  { code: "pl", name: "Polish" },
  { code: "cs", name: "Czech" },
  { code: "sk", name: "Slovak" },
  { code: "ro", name: "Romanian" },
  { code: "bg", name: "Bulgarian" },
  { code: "hu", name: "Hungarian" },
  { code: "el", name: "Greek" },
  { code: "tr", name: "Turkish" },
  { code: "ru", name: "Russian" },
  { code: "uk", name: "Ukrainian" },
  { code: "ar", name: "Arabic" },
  { code: "he", name: "Hebrew" },
  { code: "ja", name: "Japanese" },
  { code: "ko", name: "Korean" },
  { code: "zh", name: "Chinese (Simplified)" },
  { code: "zh-Hant", name: "Chinese (Traditional)" },
  { code: "hi", name: "Hindi" },
  { code: "id", name: "Indonesian" },
  { code: "ms", name: "Malay" },
  { code: "th", name: "Thai" },
  { code: "vi", name: "Vietnamese" },
] as const;

export type LanguageCode = (typeof LANGUAGES)[number]["code"];

/** A campaign's language: one of LANGUAGES, or "lead" for each lead's own. */
export type CampaignLanguage = LanguageCode | "lead";

/** "German" for "de". English for "" and codes from before a language was added. */
export function languageName(code: string): string {
  return LANGUAGES.find((l) => l.code === code)?.name ?? "English";
}

/** Where a lead's own language came from, as the backend's language::OWN_JOIN says. */
export const LANGUAGE_SOURCES = {
  set: "Set on the lead",
  country: "From their country",
  site: "From their company's website",
  default: "The default, with no country or website to go by",
} as const;

export type LanguageSource = keyof typeof LANGUAGE_SOURCES;
