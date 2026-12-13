import { QaspaLogo } from "../../shared/live-ui/interface/qaspa-logo";
import Close from "../assets/close.svg";
import Menu from "../assets/menu.svg";
import ThemeToggle from "../components/ThemeToggle";
import DesktopMenu from "./DesktopMenu";
import MobileMenu from "./MobileMenu";
import { NetworkTag } from "../components/Tag";
import SearchBox from "./SearchBox";
import { useState } from "react";
import { Link } from "react-router";

const Header = ({
  expanded,
  setExpanded,
}: {
  expanded: boolean;
  setExpanded: (value: boolean) => void;
  ref?: React.RefObject<HTMLDivElement>;
}) => {
  const [searchValue, setSearchValue] = useState("");

  return (
    <div
      id="header"
      className={`flex w-full flex-col items-stretch rounded-b-4xl bg-white px-2 py-4 text-base transition-all duration-600 dark:bg-slate-800 dark:text-gray-100 ${expanded ? "h-[100vh] overflow-hidden rounded-b-none sm:h-auto sm:rounded-b-4xl" : ""}`}
    >
      <div className="md:text-md flex w-full flex-row items-center">
        <Link to={"/"} className="ms-4 flex items-center gap-2 text-2xl font-medium whitespace-nowrap">
          <QaspaLogo className="h-10 w-10 shrink-0"/> Qaspa <span className="text-primary">Explorer</span>
        </Link>
        <span className="mx-3">
          <NetworkTag />
        </span>
        <SearchBox value={searchValue} className="hidden min-w-0 max-w-170 flex-1 lg:flex" onChange={setSearchValue} />

        <DesktopMenu />
        <ThemeToggle />
        <div
          className={`hover:fill-primary ms-auto me-4 dark:fill-gray-100 transition-transform duration-300 hover:cursor-pointer sm:hidden ${expanded ? "rotate-360" : ""}`}
          onClick={() => setExpanded(!expanded)}
        >
          {!expanded ? <Menu /> : <Close />}
        </div>
      </div>

      {!expanded && <div className="mx-4 mt-4 lg:hidden">
        <SearchBox value={searchValue} className="w-full" onChange={setSearchValue} />
      </div>}

      <MobileMenu showMenu={expanded} onCloseRequest={() => setExpanded(false)} />
    </div>
  );
};

export default Header;
