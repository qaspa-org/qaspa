import { Link } from "react-router";

const Footer = () => {
  return (
    <div className="sm:text-md mt-auto flex w-full flex-col items-start rounded-t-4xl bg-black px-4 pb-6 text-white sm:px-24 sm:pb-6">
      <span className="pt-12 text-2xl font-medium sm:pt-14">
        Qaspa <span className="text-gray-400">Explorer</span>
      </span>

      <div className="flex w-full flex-row justify-start pt-9 text-gray-500">
        <span>Explore</span>
      </div>
      <div className="jusitfy-around mt-1 flex w-full flex-row flex-wrap gap-x-6 gap-y-5 text-white sm:mt-2 sm:gap-x-10">
        <Link to={"/blocks"} className="link-container">
          Blocks
        </Link>
        <Link to={"/transactions"} className="link-container">
          Transactions
        </Link>
        <Link to={"/addresses"} className="link-container">
          Addresses
        </Link>
      </div>

      <div className="my-4 h-[1px] w-full bg-gray-900" />

      <span className="text-gray-500">© 2026 Qaspa</span>
    </div>
  );
};

export default Footer;
