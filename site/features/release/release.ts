import { REPOSITORY } from "@/features/site/site";

/** The only place that names the version of the downloads. */
export const VERSION = "0.0.2";

const FOLDER = `${REPOSITORY}/releases/download/v${VERSION}`;
const file = (ending: string) => `${FOLDER}/letter-${VERSION}-${ending}`;

/** Every file of a release, by the name the dictionary uses for it. */
export const FILES = {
  windows: file("windows-x64-setup.exe"),
  windowsZip: file("windows-x64.zip"),
  macArm: file("macos-arm64.dmg"),
  macIntel: file("macos-x64.dmg"),
  deb: file("linux-x64.deb"),
  tar: file("linux-x64.tar.gz"),
} as const;

export type FileId = keyof typeof FILES;
export type SystemId = "windows" | "mac" | "linux";

export const SYSTEMS: readonly { id: SystemId; files: readonly FileId[] }[] = [
  { id: "windows", files: ["windows", "windowsZip"] },
  { id: "mac", files: ["macArm", "macIntel"] },
  { id: "linux", files: ["deb", "tar"] },
];

export const RELEASE_PAGE = `${REPOSITORY}/releases/tag/v${VERSION}`;
