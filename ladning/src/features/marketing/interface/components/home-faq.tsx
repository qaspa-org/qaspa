"use client";

import { ChevronDown } from "lucide-react";
import AnimatedContent from "../../../../../vendor/react-bits/animated-content";
import { useId, useState } from "react";

const faqItems = [
  {
    question: "What makes Qaspa different?",
    answer: "Qaspa starts a new money history that is quantum-ready from the first block. Other networks carry old coins with older locks and plan to move them later.",
  },
  {
    question: "Does quantum-ready mean unbreakable?",
    answer: "No. Qaspa uses standardized post-quantum signatures, but wallets, software and the full network still need independent security review before launch.",
  },
  {
    question: "Is Qaspa private?",
    answer: "The first release has transparent payments. A later update is designed to add optional private receiving. Amounts stay public, so this is not full anonymity.",
  },
  {
    question: "Can I use or mine Qaspa today?",
    answer: "Not yet on a public network. The code and test tools are open source for developers. Do not use test builds to hold real money.",
  },
  {
    question: "What does fair launch mean?",
    answer: "Everyone starts equal: open mining, no hidden premine and no special allocation. How decentralized the network really is will be measured, not promised.",
  },
] as const;

export function HomeFaq(): React.ReactElement {
  const [openIndex, setOpenIndex] = useState<number | null>(null);
  const baseId = useId();

  return (
    <section
      aria-labelledby="home-faq-title"
      id="faq" className="mx-auto w-[calc(100%-2rem)] max-w-4xl sm:w-[calc(100%-3rem)]"
    >
      <div className="rr-reveal text-center">
        <h2
          id="home-faq-title"
          className="text-3xl font-semibold tracking-tight text-cyan-50 sm:text-4xl"
        >
          Questions
        </h2>
      </div>

      <AnimatedContent className="mt-8 grid gap-3" animateOpacity={false} distance={40} stagger={0.08} duration={0.7} threshold={0.1}>
        {faqItems.map((item, index) => {
          const open = openIndex === index;
          const triggerId = `${baseId}-faq-trigger-${index}`;
          const panelId = `${baseId}-faq-panel-${index}`;

          return (
            <div
              key={item.question}
              className={`home-faq-item rounded-2xl border bg-[var(--rr-surface-panel)] transition-colors duration-300 ${
                open
                  ? "border-cyan-200/30"
                  : "border-cyan-200/14 hover:border-cyan-200/26"
              }`}
            >
              <button
                id={triggerId}
                type="button"
                aria-controls={panelId}
                aria-expanded={open}
                onClick={() => setOpenIndex(open ? null : index)}
                className="group flex w-full cursor-pointer items-center justify-between gap-4 rounded-2xl px-5 py-4 text-left text-base font-semibold text-cyan-50 focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-300"
              >
                <span className="flex min-w-0 items-center gap-3">
                  <span
                    aria-hidden="true"
                    className={`font-mono text-[0.66rem] font-semibold tracking-[0.16em] transition-colors duration-300 ${
                      open ? "text-lime-300" : "text-slate-500"
                    }`}
                  >
                    {String(index + 1).padStart(2, "0")}
                  </span>
                  {item.question}
                </span>
                <span
                  aria-hidden="true"
                  className={`grid size-8 shrink-0 place-items-center rounded-full border transition duration-300 ${
                    open
                      ? "rotate-180 border-lime-300/40 bg-lime-300/[0.08] text-lime-200"
                      : "border-cyan-200/15 text-cyan-200 group-hover:border-cyan-200/35"
                  }`}
                >
                  <ChevronDown className="size-4" />
                </span>
              </button>

              <div
                id={panelId}
                aria-hidden={!open}
                className={`grid transition-[grid-template-rows,opacity] duration-300 ease-out motion-reduce:transition-none ${
                  open
                    ? "grid-rows-[1fr] opacity-100"
                    : "grid-rows-[0fr] opacity-0"
                }`}
              >
                <div className="overflow-hidden">
                  <p className="px-5 pb-5 pl-[3.25rem] text-sm leading-6 text-slate-400">
                    {item.answer}
                  </p>
                </div>
              </div>
            </div>
          );
        })}
      </AnimatedContent>
    </section>
  );
}
