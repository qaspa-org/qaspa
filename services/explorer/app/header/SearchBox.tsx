import Spinner from "../Spinner";
import Error from "../assets/error.svg";
import Search from "../assets/search.svg";
import { useBlockById } from "../hooks/useBlockById";
import { useTransactionById } from "../hooks/useTransactionById";
import { isValidHashSyntax, isValidKaspaAddressSyntax } from "../utils/kaspa";
import { useCallback, useEffect, useRef, useState } from "react";
import { useNavigate } from "react-router";

interface Props {
  className?: string;
  value: string;
  onChange: (e: string) => void;
}

const SearchBox = (props: Props) => {
  const inputFieldRef = useRef<HTMLInputElement | null>(null);
  const [invalidInput, setInvalidInput] = useState(false);
  const navigate = useNavigate();
  const [searchHashValue, setSearchHashValue] = useState<string>("");
  // Track the latest search to prevent stale navigation
  const latestSearchRef = useRef<string>("");
  const { isError, isSuccess, isLoading } = useBlockById(searchHashValue);
  const {
    isSuccess: txIsSuccess,
    isError: txIsError,
    isLoading: txIsLoading,
  } = useTransactionById(isError ? searchHashValue : "");

  const navigateAndReset = useCallback(
    (to: string) => {
      props.onChange("");
      setSearchHashValue("");
      navigate(to);
    },
    [navigate, props]
  );

  // Navigate to block if found (prioritize block over transaction)
  useEffect(() => {
    if (isSuccess && searchHashValue && searchHashValue === latestSearchRef.current) {
      navigateAndReset(`/blocks/${searchHashValue}`);
    }
  }, [isSuccess, navigateAndReset, searchHashValue]);

  // Navigate to transaction only if block was not found
  useEffect(() => {
    if (txIsSuccess && isError && searchHashValue && searchHashValue === latestSearchRef.current) {
      navigateAndReset(`/transactions/${searchHashValue}`);
    }
  }, [txIsSuccess, isError, navigateAndReset, searchHashValue]);

  // Show error only when both block and transaction queries failed
  useEffect(() => {
    if (isError && txIsError && searchHashValue && searchHashValue === latestSearchRef.current) {
      setInvalidInput(true);
    }
  }, [isError, txIsError, searchHashValue]);

  const handleSubmit = (e: React.FormEvent<HTMLFormElement>) => {
    const searchValue = inputFieldRef.current?.value.trim() || "";
    setSearchHashValue("");

    if (isValidKaspaAddressSyntax(searchValue)) {
      navigateAndReset(`/addresses/${searchValue}`);
    } else if (isValidHashSyntax(searchValue)) {
      latestSearchRef.current = searchValue;
      setSearchHashValue(searchValue);
    } else {
      setInvalidInput(true);
    }
    e.preventDefault();
  };

  useEffect(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      if (
        (event.key === "#" || event.key === "/" || event.key === "-") &&
        inputFieldRef.current?.getClientRects().length &&
        document.activeElement !== inputFieldRef.current
      ) {
        event.preventDefault();
        inputFieldRef.current?.focus();
      }
    };

    window.addEventListener("keydown", handleKeyDown);
    return () => {
      window.removeEventListener("keydown", handleKeyDown);
    };
  }, []);

  return (
    <div
      className={`group flex flex-row w-full items-center justify-start rounded-lg bg-gray-50 dark:bg-slate-700 p-2

       hover:bg-gray-100 dark:hover:bg-slate-600 hover:cursor-text
       outline-white dark:outline-slate-600
       active:outline-primary active:bg-white dark:active:bg-slate-800 active:outline
       focus-within:outline-primary focus-within:bg-white dark:focus-within:bg-slate-800 focus-within:outline
       focus-within:hover:bg-white dark:focus-within:hover:bg-slate-800
       transition-all duration-300
            ${props.className || ""}`}
      onClick={() => {
        inputFieldRef.current?.focus();
      }}
    >
      <Search
        className="mx-1 w-5 shrink-0 fill-gray-500 sm:mx-2"
        onClick={() => {
          inputFieldRef.current?.focus();
        }}
      />
      <form onSubmit={handleSubmit} className="min-w-0 grow">
        <input
          type="text"
          ref={inputFieldRef}
          className={`${invalidInput ? "text-error" : ""} w-full pe-2 outline-none md:lg:text-lg group bg-transparent dark:text-gray-100 dark:placeholder:text-gray-400`}
          placeholder="Search by address, transaction ID or block hash"
          onChange={(e) => {
            setInvalidInput(false);
            return props.onChange(e.target.value);
          }}
          value={props.value}
        />
      </form>
      <div
        className="ms-auto hidden w-6 h-6 items-center justify-center rounded-sm bg-white dark:bg-slate-600 text-gray-500 dark:text-gray-400 sm:flex
       group-focus-within:hidden group-active:hidden"
      >
        {invalidInput ? (
          <Error className="fill-alert h-5 w-5" />
        ) : isLoading || txIsLoading ? (
          <Spinner className="fill-primary h-5 w-5 animate-spin" />
        ) : (
          "/"
        )}
      </div>
    </div>
  );
};
export default SearchBox;
