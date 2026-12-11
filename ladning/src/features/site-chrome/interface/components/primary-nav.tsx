const items = [
  { href: "#protocol", label: "Protocol" },
  { href: "#ownership", label: "Ownership" },
  { href: "#roadmap", label: "Roadmap" },
  { href: "#faq", label: "FAQ" },
] as const;

function Links(): React.ReactElement {
  return <>{items.map((item) => <a key={item.href} href={item.href}>{item.label}</a>)}</>;
}

export function PrimaryNav(): React.ReactElement {
  return <nav aria-label="Primary navigation" className="qaspa-nav relative flex items-center gap-1"><Links /></nav>;
}

export function CompactPrimaryNav(): React.ReactElement {
  return <nav aria-label="Mobile navigation" className="qaspa-nav flex flex-wrap items-center justify-center gap-2 border-t border-cyan-200/10 px-2 lg:hidden"><Links /></nav>;
}
