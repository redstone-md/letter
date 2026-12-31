import type { LayoutProps, Metadata } from "volt-rs";
import { useLocale } from "volt-rs/navigation";

import { toLocale, wordsOf } from "@/features/i18n/words";
import { Boot } from "@/features/site/boot";
import { asset, home, ORIGIN } from "@/features/site/site";
import { onest } from "./fonts";
import "./globals.css";

export function generateMetadata({ locale }: { locale: string }): Metadata {
  const language = toLocale(locale);
  const { title, description, socialAlt } = wordsOf(language).site;
  const image = { url: ORIGIN + asset("social.jpg"), width: 1280, height: 640, alt: socialAlt };
  return {
    title,
    description,
    alternates: { canonical: ORIGIN + home(language) },
    openGraph: {
      type: "website",
      siteName: "Letter",
      title,
      description,
      url: ORIGIN + home(language),
      locale: language === "ru" ? "ru_RU" : "en_US",
      images: [image],
    },
    twitter: { card: "summary_large_image", title, description, images: [image] },
  };
}

export const viewport = {
  themeColor: [
    { media: "(prefers-color-scheme: light)", color: "#c3d2f5" },
    { media: "(prefers-color-scheme: dark)", color: "#18257a" },
  ],
  colorScheme: "light dark",
};

export default function RootLayout({ children }: LayoutProps) {
  return (
    // Boot adds data attributes to html before React arrives.
    <html lang={useLocale()} className={onest.variable} suppressHydrationWarning>
      <head>
        <Boot />
      </head>
      <body>{children}</body>
    </html>
  );
}
