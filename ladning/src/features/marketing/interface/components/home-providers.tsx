import { ShieldCheck, Network, Pickaxe, Coins, Code2 } from "lucide-react";

const pillars = [
  { icon: ShieldCheck, label: "ML-DSA" },
  { icon: Network, label: "GHOSTDAG" },
  { icon: Pickaxe, label: "Proof of work" },
  { icon: Coins, label: "Fair-launch design" },
  { icon: Code2, label: "Open source" },
] as const;

export function HomeProviders(): React.ReactElement {
  return (
    <ul className="rr-home-providers" aria-label="Qaspa design pillars">
      {pillars.map(({ icon: Icon, label }) => (
        <li key={label}><Icon size={17} aria-hidden="true" />{label}</li>
      ))}
    </ul>
  );
}
