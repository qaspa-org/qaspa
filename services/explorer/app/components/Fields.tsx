import Tooltip, { TooltipDisplayMode } from "../Tooltip";
import InfoIcon from "../assets/info.svg";
import type { ReactNode } from "react";

/** A titled card of a detail page. */
export const Section = ({ title, testId, children }: { title: ReactNode; testId?: string; children: ReactNode }) => (
  <div
    className="flex w-full flex-col gap-y-2 rounded-4xl bg-white p-4 text-left text-black sm:p-8 dark:bg-slate-800 dark:text-gray-100"
    data-testid={testId}
  >
    <h2 className="text-xl">{title}</h2>
    {children}
  </div>
);

export const Fields = ({ children }: { children: ReactNode }) => (
  <div className="grid grid-cols-1 gap-x-14 gap-y-2 sm:grid-cols-[auto_1fr]">{children}</div>
);

/** One labelled value; `info` explains it on hover. */
export const Field = ({ name, info, children }: { name: string; info: string; children: ReactNode }) => (
  <>
    <div className="mt-2 flex flex-row items-start fill-gray-500 text-gray-500 sm:col-start-1 sm:mt-0 dark:fill-gray-400 dark:text-gray-400">
      <Tooltip message={info} display={TooltipDisplayMode.Hover} multiLine>
        <InfoIcon className="h-4 w-4" />
      </Tooltip>
      <span className="ms-1 whitespace-nowrap">{name}</span>
    </div>
    <div className="break-all">{children}</div>
  </>
);

/** Long hex data (signature scripts are kilobytes): its size and a prefix. */
export const Bytes = ({ hex }: { hex: string }) => (
  <span className="font-mono text-gray-600 dark:text-gray-300">
    {hex.length / 2} bytes · {hex.length > 64 ? `${hex.slice(0, 64)}…` : hex}
  </span>
);
