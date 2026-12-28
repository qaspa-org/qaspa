import ChevronUp from "../assets/chevron-up.svg";
import { useState } from "react";
import { NavLink } from "react-router";
import { STAGE_A_PRIVACY } from "../utils/qaspa";

const MAIN_MENU = [
  {
    name: "Explore",
    expandable: true,
    children: [
      {
        name: "Blocks",
        linkTo: "/blocks",
      },
      {
        name: "Transactions",
        linkTo: "/transactions",
      },
      {
        name: "Addresses",
        linkTo: "/addresses",
      },
      {
        name: "Mempool",
        linkTo: "/mempool",
      },
    ],
  },
  // Stage A only (utils/qaspa STAGE_A_PRIVACY)
  ...(!STAGE_A_PRIVACY ? [] : [{
    name: "Privacy",
    expandable: true,
    children: [
      {
        name: "Stealth Outputs",
        linkTo: "/stealth",
      },
      {
        name: "Scan by View Tag",
        linkTo: "/stealth/scan",
      },
    ],
  }]),
  {
    name: "Analytics",
    linkTo: "/analytics",
  },
];

interface MenuItemProps {
  name: string;
  linkTo?: string;
  expandable?: boolean;
  children?: Array<{
    name: string;
    linkTo: string;
  }>;
}

const MenuItem = ({ name, linkTo, children }: MenuItemProps) => {
  const [open, setOpen] = useState(false);

  if (linkTo) {
    return <NavLink className="p-2 hover:text-primary" to={linkTo}>{name}</NavLink>;
  }

  return (
    <div className="relative" onMouseEnter={() => setOpen(true)} onMouseLeave={() => setOpen(false)}
      onKeyDown={(event) => { if (event.key === "Escape") { setOpen(false); (event.currentTarget.querySelector("button") as HTMLButtonElement)?.focus(); } }}
      onBlur={(event) => { if (!event.currentTarget.contains(event.relatedTarget)) setOpen(false); }}>
      <button type="button" className="flex items-center p-2 hover:text-primary" aria-expanded={open}
        aria-haspopup="true" onClick={() => setOpen(true)}>
        {name}<ChevronUp className={`ms-1 h-4 w-4 transition-transform ${open ? "rotate-0" : "rotate-180"}`} />
      </button>
      {open && children && (
        <div className="absolute left-1/2 z-20 -translate-x-1/2 pt-4">
          <div className="flex w-48 flex-col rounded-2xl bg-white p-4 text-black shadow-lg dark:bg-slate-800 dark:text-gray-100">
            {children.map((item) => <NavLink key={item.linkTo} to={item.linkTo} onClick={() => setOpen(false)}
              className="w-full rounded-lg p-2 hover:bg-gray-25 focus:bg-gray-25 dark:hover:bg-slate-700 dark:focus:bg-slate-700">{item.name}</NavLink>)}
          </div>
        </div>
      )}
    </div>
  );
};

const DesktopMenu = () => {
  return (
    <div className="ms-auto hidden flex-row gap-x-4 pr-6 sm:flex">
      {MAIN_MENU.map((menuItem) => (
        <MenuItem
          key={menuItem.name}
          name={menuItem.name}
          linkTo={menuItem.linkTo || ""}
          expandable={menuItem.expandable}
          children={menuItem.children}
        />
      ))}
    </div>
  );
};

export default DesktopMenu;
