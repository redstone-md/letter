/**
 * Writes the system of the visitor to data-system on html: windows, mac, linux or phone. Other systems get nothing
 * and see the button that leads to all files. ?system=mac and so on plays another visitor; ?system=other is one of those others.
 * On a Mac data-chip says arm or x86 where the browser tells it.
 * Self-contained: see Boot.
 */
export function detectSystem(): void {
  interface Hints {
    platform?: string;
    getHighEntropyValues?: (names: string[]) => Promise<{ architecture?: string }>;
  }
  const root = document.documentElement;
  const agent = navigator.userAgent;
  const hints = (navigator as { userAgentData?: Hints }).userAgentData;
  const played = new URLSearchParams(location.search).get("system");
  // An iPad says that it is a Mac, but no Mac has a touch screen.
  const tablet = /Macintosh/.test(agent) && navigator.maxTouchPoints > 1;
  const names: [string, RegExp][] = [
    ["phone", /android|iphone|ipad|mobile/i],
    ["windows", /windows/i],
    ["mac", /macintosh|mac os/i],
    ["linux", /linux/i],
  ];
  const seen = tablet ? "phone" : names.find(([, pattern]) => pattern.test(agent))?.[0];
  const system = played ? names.find(([name]) => name === played)?.[0] : seen;
  if (!system) return;
  root.dataset.system = system;
  if (system !== "mac") return;
  const chip = new URLSearchParams(location.search).get("chip");
  if (chip) root.dataset.chip = chip;
  else if (!played) {
    hints
      ?.getHighEntropyValues?.(["architecture"])
      .then(({ architecture }) => {
        if (architecture) root.dataset.chip = architecture;
      })
      .catch(() => undefined);
  }
}
