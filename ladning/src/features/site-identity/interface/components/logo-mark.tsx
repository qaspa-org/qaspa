export function LogoMark({ size = "xs", className = "" }: { size?: "xs" | "sm"; className?: string }): React.ReactElement {
  return <svg aria-hidden="true" className={`qaspa-mark ${className}`} style={size === "sm" ? { width: "3rem", height: "3rem" } : undefined} viewBox="0 0 48 48">
    <rect width="48" height="48" rx="11" fill="#102938" />
    <circle cx="22" cy="22" r="12" fill="none" stroke="#7de7ff" strokeWidth="3.6" />
    <path d="M26 27 36 37" stroke="#c9ff7d" strokeWidth="3.6" strokeLinecap="round" />
    <circle cx="22" cy="22" r="3.1" fill="#c9ff7d" />
    <path d="M22 22 34 22M22 22 22 10" stroke="#7de7ff" strokeOpacity=".6" strokeWidth="1.3" />
  </svg>;
}
