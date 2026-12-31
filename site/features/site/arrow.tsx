/** The sign of every button that starts or leads to a download. */
export function DownloadArrow({ className }: { className?: string }) {
  return (
    <svg
      className={className}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="2.6"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d="M12 3v12M6.5 10 12 15.5 17.5 10M4 20.5h16" />
    </svg>
  );
}
