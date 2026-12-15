import ChevronUp from "../assets/chevron-up.svg";
import { useEffect, useState } from "react";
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

const MenuItem = (props: MenuItemProps) => {
  const [menuEnabled, setMenuEnabled] = useState(false);

  // Enable menu after initial render to prevent flash on page load
  useEffect(() => {
    const timeout = setTimeout(() => setMenuEnabled(true), 100);
    return () => clearTimeout(timeout);
  }, []);

  const InnerLink = () => (
    <div className="group hover:text-primary hover:fill-primary relative p-2 hover:cursor-pointer">
      <span className="flex flex-row items-center justify-center">
        {props.name}
        {props.expandable && (
          <ChevronUp className="group-hover:fill-primary ms-1 h-4 w-4 -rotate-180 duration-200 group-hover:block group-hover:rotate-0" />
        )}
      </span>

      {props.children && menuEnabled && (
        <>
          <HiddenDiv />
          <div className="absolute left-1/2 z-2 mt-4 hidden w-48 -translate-x-1/2 flex-col rounded-2xl bg-white dark:bg-slate-800 p-4 text-black dark:text-gray-100 shadow-[0px_4px_32px_0px] shadow-[#00000012] dark:shadow-[#00000040] group-hover:flex">
            {props.children.map((menuItem) => (
              <NavLink key={menuItem.linkTo} to={menuItem.linkTo} onClick={() => setMenuEnabled(false)}>
                <div className="hover:bg-gray-25 dark:hover:bg-slate-700 outline-gray-25 transition-ease-out w-full rounded-lg p-2 transition-all duration-300 hover:outline">
                  {menuItem.name}
                </div>
              </NavLink>
            ))}
          </div>
        </>
      )}
    </div>
  );

  return props.linkTo ? (
    <NavLink to={props.linkTo}>
      <InnerLink />
    </NavLink>
  ) : (
    <InnerLink />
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

const HiddenDiv = () => (
  <div className="absolute left-1/2 mt-2 hidden h-6 w-48 -translate-x-1/2 flex-col group-hover:flex" />
);

export default DesktopMenu;
