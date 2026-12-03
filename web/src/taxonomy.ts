// Categories and built-in styles, from the Rust core (kept in sync by a test in crates/fq-wasm).
import taxonomy from "./taxonomy.json";

export type Category = { id: string; label: string; slot: string };
export const categories: Category[] = taxonomy.categories;
export const styles: string[] = taxonomy.styles;
