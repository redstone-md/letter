import localFont from "volt-rs/font/local";

/** Subsets of crates/letter-app/assets/fonts, made by scripts/fonts.sh. */
export const onest = localFont({
  src: [
    { path: "./fonts/onest-regular.woff2", weight: "400", style: "normal" },
    { path: "./fonts/onest-semibold.woff2", weight: "600", style: "normal" },
    { path: "./fonts/onest-bold.woff2", weight: "700", style: "normal" },
  ],
  variable: "--font-onest",
  fallback: ["Onest Fallback", "system-ui", "sans-serif"],
});
