import { useId } from "react";

/** The same Q/key mark used by the Qaspa landing. */
export function QaspaLogo({className = ""}:{className?:string}) {
  const gradient = useId();
  return <svg aria-hidden="true" className={className} viewBox="0 0 48 48">
    <defs><linearGradient id={gradient} x1="8" y1="8" x2="40" y2="40" gradientUnits="userSpaceOnUse">
      <stop offset="0" stopColor="#4fd8f5"/><stop offset="1" stopColor="#c9ff7d"/>
    </linearGradient></defs>
    <rect width="48" height="48" rx="12" fill="#0b1a24"/>
    <g fill="none" stroke={`url(#${gradient})`} strokeWidth="4" strokeLinecap="round" strokeLinejoin="round">
      <circle cx="20" cy="20" r="9"/><path d="M26.5 26.5 38 38 33.8 42.2M33.4 33.4 29.2 37.6"/>
    </g><circle cx="20" cy="20" r="2.4" fill="#c9ff7d"/>
  </svg>;
}
