"use client";
import type { ReactNode } from "react";
import { formatIndexedSupply, type ActivityTransaction } from "../domain/snapshot";

/** Shared, framework-neutral view. It never owns fetch state or invents monetary values. */
export function LatestTransactions({rows, status, renderLink}:{
  rows: readonly ActivityTransaction[] | undefined;
  status: string;
  renderLink?: (id:string) => ReactNode;
}) {
  return <section className="qaspa-live-txs" aria-label="Latest transactions" data-testid="latest-transactions">
    <div className="qaspa-live-txs__header"><h2>Latest transactions</h2><span data-testid="latest-transactions-state">{status}</span></div>
    {rows?.length ? <div className="qaspa-live-txs__scroll"><table>
      <thead><tr><th scope="col">Transaction</th><th scope="col">Type</th><th scope="col">Output total</th><th scope="col">Status</th><th scope="col">Time (UTC)</th></tr></thead>
      <tbody>{rows.map(t => {
        const time=new Date(Number(t.timestampMs)).toISOString();
        return <tr key={t.id} data-transaction-id={t.id} className="qaspa-live-txs__new">
          <td title={t.id}>{renderLink?renderLink(t.id):<code>{t.id.slice(0,12)}…</code>}</td>
          <td>{t.kind==="mining_reward"?"Mining reward":t.kind==="pq_payment"?"PQ payment":t.kind==="transaction"?"Transaction":"—"}</td>
          <td className="qaspa-live-txs__amount">{t.outputTotalSompi===null?"—":formatIndexedSupply(t.outputTotalSompi)}</td>
          <td>{t.accepted===null?"Observed":t.accepted?"Accepted":"Not accepted"}</td>
          <td><time dateTime={time}>{time.slice(11,19)}</time></td>
        </tr>;
      })}</tbody>
    </table></div>:rows?<p>No indexed transactions in the recent window.</p>:<p>Awaiting indexed transactions…</p>}
    <small>Output total includes change; it is not a net transfer amount.</small>
  </section>;
}
