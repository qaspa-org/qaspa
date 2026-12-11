"use client";

import { useState } from "react";
import {
  AlertCircle,
  CheckCircle2,
  GitCommitHorizontal,
  Radio,
  ShieldAlert,
} from "lucide-react";
import { LogoMark } from "../../../site-identity/interface/components/logo-mark";

type PreviewView = "findings" | "commits" | "usage";

const findings = [
  { severity: "01", tone: "minor", title: "ML-DSA payment authorization" },
  { severity: "02", tone: "minor", title: "Independent monetary history" },
  { severity: "03", tone: "minor", title: "Open proof-of-work participation" },
] as const;

const commits = [
  { label: "Genesis", detail: "Fresh monetary history", hash: "01" },
  { label: "Mine", detail: "Proof-of-work reward", hash: "02" },
  { label: "Pay", detail: "PQ-authorized payment", hash: "03" },
] as const;

const views: { id: PreviewView; label: string }[] = [
  { id: "findings", label: "Ownership" },
  { id: "commits", label: "Lifecycle" },
  { id: "usage", label: "Architecture" },
];

export function HomeVisualPreview(): React.ReactElement {
  const [view, setView] = useState<PreviewView>("findings");

  return (
    <div
      className="rr-home-window"
      aria-label="Illustrative Qaspa architecture"
    >
      <div className="rr-home-window__header">
        <span className="rr-home-window__identity">
          <LogoMark size="xs" />
          <span>
            <strong>Qaspa</strong>
            <small>conceptual protocol</small>
          </span>
        </span>
        <span className="rr-home-window__state">
          <CheckCircle2 aria-hidden="true" size={14} />
          Design overview
        </span>
      </div>

      <div
        className="rr-home-window__tabs"
        role="group"
        aria-label="Explore the example"
      >
        {views.map((item) => (
          <button
            key={item.id}
            type="button"
            aria-pressed={view === item.id}
            onClick={() => setView(item.id)}
            className="rr-home-window__tab"
          >
            {item.label}
          </button>
        ))}
      </div>

      <div
        className="rr-home-window__body"
        aria-live="polite"
        aria-atomic="true"
      >
        {view === "findings" ? (
          <div className="rr-home-window__scene" key="findings">
            <div className="rr-home-window__scene-title">
              <span>
                <ShieldAlert size={16} aria-hidden="true" /> Ownership principles
              </span>
              <strong>03</strong>
            </div>
            <ol className="rr-home-findings">
              {findings.map((finding, index) => (
                <li
                  className="rr-home-finding"
                  key={finding.title}
                  style={{ animationDelay: `${index * 130}ms` }}
                >
                  <span
                    className={`rr-home-finding__severity rr-home-finding__severity--${finding.tone}`}
                  >
                    {finding.severity}
                  </span>
                  <span className="rr-home-finding__title">
                    {finding.title}
                  </span>
                  <span className="rr-home-finding__index" aria-hidden="true">
                    0{index + 1}
                  </span>
                </li>
              ))}
            </ol>
            <div className="rr-home-window__foot">
              <Radio size={13} aria-hidden="true" /> Post-quantum · independent · open
            </div>
          </div>
        ) : view === "commits" ? (
          <div className="rr-home-window__scene" key="commits">
            <div className="rr-home-window__scene-title">
              <span>
                <GitCommitHorizontal size={16} aria-hidden="true" /> Monetary lifecycle
              </span>
              <strong>03</strong>
            </div>
            <ol className="rr-home-commits">
              {commits.map((commit, index) => (
                <li
                  className="rr-home-commit"
                  key={commit.hash}
                  style={{ animationDelay: `${index * 140}ms` }}
                >
                  <span className="rr-home-commit__node" aria-hidden="true" />
                  <span>
                    <strong>{commit.label}</strong>
                    <small>{commit.detail}</small>
                  </span>
                  <code>{commit.hash}</code>
                </li>
              ))}
            </ol>
            <div className="rr-home-window__foot">
              Illustrative sequence · not live transactions
            </div>
          </div>
        ) : (
          <div className="rr-home-window__scene" key="usage">
            <div className="rr-home-window__scene-title">
              <span>
                <AlertCircle size={16} aria-hidden="true" /> Architecture
              </span>
              <strong>03</strong>
            </div>
            <div className="rr-home-usage">
              <div>
                <small>OWNERSHIP</small>
                <strong>ML-DSA</strong>
                <span>Post-quantum signatures</span>
              </div>
              <div>
                <small>NETWORK</small>
                <strong>BlockDAG</strong>
                <span>Parallel blocks</span>
              </div>
              <div>
                <small>CUSTODY</small>
                <strong>Your keys</strong>
                <span>Owner-controlled recovery</span>
              </div>
            </div>
            <div className="rr-home-window__foot">
              Concept only · no live telemetry
            </div>
          </div>
        )}
      </div>
      <p className="rr-home-window__disclaimer">
        Architecture illustration · not a live network
      </p>
    </div>
  );
}
