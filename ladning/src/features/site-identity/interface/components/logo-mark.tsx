/**
 * Qaspa mark: a Q that is also a key. The ring is the coin, the shaft with two
 * teeth is the key that only the owner holds.
 */
export function LogoMark({ size = "xs", className = "" }: { size?: "xs" | "sm"; className?: string }): React.ReactElement {
  return <svg aria-hidden="true" className={`qaspa-mark ${className}`} style={size === "sm" ? { width: "3rem", height: "3rem" } : undefined} viewBox="0 0 48 48">
    <defs>
      <linearGradient id="qaspa-mark-ring" x1="8" y1="8" x2="40" y2="40" gradientUnits="userSpaceOnUse">
        <stop offset="0" stopColor="#4fd8f5" />
        <stop offset="1" stopColor="#c9ff7d" />
      </linearGradient>
    </defs>
    <rect width="48" height="48" rx="12" fill="#0b1a24" />
    <g fill="none" stroke="url(#qaspa-mark-ring)" strokeWidth="4" strokeLinecap="round" strokeLinejoin="round">
      <circle cx="20" cy="20" r="9" />
      <path d="M26.5 26.5 38 38 33.8 42.2M33.4 33.4 29.2 37.6" />
    </g>
    <circle cx="20" cy="20" r="2.4" fill="#c9ff7d" />
  </svg>;
}
