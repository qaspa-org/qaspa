import { withSocialMeta } from "../utils/seo";
import { STAGE_A_PRIVACY } from "../utils/qaspa";
import { useState, useCallback, useRef, useEffect } from "react";
import { Link } from "react-router";

import ErrorMessage from "../ErrorMessage";
import { getStealthOutputs, type StealthOutput } from "../api/qaspa-api-client";
import { StealthScanner, parseStealthAddressPayload } from "../crypto/stealth-scanner";
import { decodeStealthAddress } from "../crypto/bech32";
import { StealthOutputCard } from "../components/stealth";
import FooterHelper from "../layout/FooterHelper";
import { formatSompi, parseSompi } from "../utils/sompi";

export function meta() {
  return withSocialMeta([
    { title: "Secure Stealth Scanner | Qaspa Explorer" },
    {
      name: "description",
      content:
        "Scan for your stealth payments securely. Your keys never leave the browser.",
    },
    {
      name: "keywords",
      content: "Qaspa, stealth, scan, privacy, blockchain, secure, client-side",
    },
  ]);
}

interface FoundOutput extends StealthOutput {
  blinding_factor: string;
}

interface ScanProgress {
  scanned: number;
  total: number;
  matches: number;
  status: "idle" | "scanning" | "completed" | "error";
}

/** Stage A only: a direct link answers 404 in the Stage B profile. */
export function loader() {
  if (!STAGE_A_PRIVACY) throw new Response("Not Found", { status: 404 });
  return null;
}

export default function StealthScanRoute() {
  // Keys stored ONLY in React state - NEVER sent to server
  const [scanSecret, setScanSecret] = useState<string>("");
  const [spendPubkey, setSpendPubkey] = useState<string>("");
  const [stealthAddress, setStealthAddress] = useState<string>("");

  const [inputError, setInputError] = useState<string | null>(null);
  const [myOutputs, setMyOutputs] = useState<FoundOutput[]>([]);
  const [progress, setProgress] = useState<ScanProgress>({
    scanned: 0,
    total: 0,
    matches: 0,
    status: "idle",
  });

  const scannerRef = useRef<StealthScanner | null>(null);
  const abortRef = useRef<boolean>(false);

  // Cleanup scanner on unmount
  useEffect(() => {
    return () => {
      if (scannerRef.current) {
        scannerRef.current.destroy();
        scannerRef.current = null;
      }
    };
  }, []);

  // Parse stealth address to extract spend_pubkey
  const handleAddressInput = useCallback((address: string) => {
    setStealthAddress(address);
    setInputError(null);

    // Try to extract spend_pubkey from stealth address
    // Format: qstest:... or qs:... with 64-byte payload
    const match = address.match(/^(qs|qstest):([a-zA-Z0-9]+)$/);
    if (match) {
      try {
        const decoded = decodeStealthAddress(address);
        // Auto-fill spend_pubkey from decoded address
        setSpendPubkey(decoded.spendPubkey);
      } catch (e) {
        // Show decoding error to user
        if (e instanceof Error) {
          setInputError(`Address decode error: ${e.message}`);
        }
      }
    }
  }, []);

  const validateInputs = useCallback((): boolean => {
    // Validate scan_secret
    const cleanScanSecret = scanSecret.toLowerCase().replace(/^0x/, "");
    if (cleanScanSecret.length !== 64) {
      setInputError("scan_secret must be 32 bytes (64 hex characters)");
      return false;
    }
    if (!/^[0-9a-f]+$/.test(cleanScanSecret)) {
      setInputError("scan_secret must be valid hexadecimal");
      return false;
    }

    // Validate spend_pubkey
    const cleanSpendPubkey = spendPubkey.toLowerCase().replace(/^0x/, "");
    if (cleanSpendPubkey.length !== 64) {
      setInputError("spend_pubkey must be 32 bytes (64 hex characters)");
      return false;
    }
    if (!/^[0-9a-f]+$/.test(cleanSpendPubkey)) {
      setInputError("spend_pubkey must be valid hexadecimal");
      return false;
    }

    setInputError(null);
    return true;
  }, [scanSecret, spendPubkey]);

  const handleScan = useCallback(async () => {
    if (!validateInputs()) return;

    abortRef.current = false;
    setMyOutputs([]);
    setProgress({ scanned: 0, total: 0, matches: 0, status: "scanning" });

    try {
      // Create scanner with user's scan_secret
      const cleanScanSecret = scanSecret.toLowerCase().replace(/^0x/, "");
      const cleanSpendPubkey = spendPubkey.toLowerCase().replace(/^0x/, "");

      scannerRef.current = new StealthScanner(cleanScanSecret);
      const found: FoundOutput[] = [];

      let cursor: string | undefined;
      let totalScanned = 0;

      // Paginate through all stealth outputs
      while (!abortRef.current) {
        const batch = await getStealthOutputs(1000, cursor);

        if (batch.outputs.length === 0) break;

        for (const output of batch.outputs) {
          if (abortRef.current) break;

          totalScanned++;

          // Client-side scan - scan_secret NEVER leaves browser
          const result = scannerRef.current.scanOutput(
            output.ephemeral_pubkey,
            output.view_tag,
            output.destination_pubkey,
            cleanSpendPubkey
          );

          if (result) {
            found.push({
              ...output,
              blinding_factor: result.blindingFactor,
            });
          }
        }

        setProgress({
          scanned: totalScanned,
          total: totalScanned, // We don't know total upfront
          matches: found.length,
          status: "scanning",
        });

        // Small delay to keep UI responsive
        await new Promise((r) => setTimeout(r, 10));

        if (!batch.next_cursor) break;
        cursor = batch.next_cursor;
      }

      setMyOutputs(found);
      setProgress((prev) => ({
        ...prev,
        status: abortRef.current ? "idle" : "completed",
      }));
    } catch (err) {
      console.error("Scan error:", err);
      setInputError(err instanceof Error ? err.message : "Scan failed");
      setProgress((prev) => ({ ...prev, status: "error" }));
    } finally {
      // Cleanup scanner
      if (scannerRef.current) {
        scannerRef.current.destroy();
        scannerRef.current = null;
      }
    }
  }, [scanSecret, spendPubkey, validateInputs]);

  const handleStop = useCallback(() => {
    abortRef.current = true;
  }, []);

  const formatAmount = (sompi: bigint) => {
    return formatSompi(sompi, { group: true, minDecimals: 2 });
  };

  const totalBalance = myOutputs
    .filter((o) => !o.is_spent)
    .reduce((sum, o) => sum + parseSompi(o.amount), 0n);

  const isScanning = progress.status === "scanning";

  return (
    <div className="w-full flex flex-col pt-4">
      <div className="flex flex-col bg-white p-4 rounded-xl shadow-md">
        <div className="flex items-center gap-3 mb-4">
          <Link
            to="/stealth"
            className="text-purple-600 hover:text-purple-800 transition-colors"
          >
            &larr; All Outputs
          </Link>
          <h1 className="text-2xl font-bold">Secure Stealth Scanner</h1>
        </div>

        {/* Security Notice */}
        <div className="mb-6 p-4 bg-green-50 border border-green-200 rounded-lg">
          <h3 className="text-green-800 font-bold flex items-center gap-2">
            <svg
              className="w-5 h-5"
              fill="none"
              stroke="currentColor"
              viewBox="0 0 24 24"
            >
              <path
                strokeLinecap="round"
                strokeLinejoin="round"
                strokeWidth={2}
                d="M12 15v2m-6 4h12a2 2 0 002-2v-6a2 2 0 00-2-2H6a2 2 0 00-2 2v6a2 2 0 002 2zm10-10V7a4 4 0 00-8 0v4h8z"
              />
            </svg>
            Secure Client-Side Scanning
          </h3>
          <p className="text-green-700 text-sm mt-1">
            Your <strong>scan_secret</strong> NEVER leaves your browser. All
            cryptographic operations are performed locally using audited{" "}
            <code className="bg-green-100 px-1 rounded">@noble/curves</code>{" "}
            library. The server only returns public blockchain data.
          </p>
        </div>

        {/* Input Form */}
        <div className="space-y-4 mb-6">
          {/* Stealth Address Input (optional - auto-fills spend_pubkey) */}
          <div>
            <label className="block text-sm font-medium text-gray-700 mb-1">
              Stealth Address (optional)
            </label>
            <input
              type="text"
              value={stealthAddress}
              onChange={(e) => handleAddressInput(e.target.value)}
              placeholder="qs:... or qstest:..."
              className="w-full px-4 py-2 border border-gray-300 rounded-lg focus:ring-2 focus:ring-purple-500 focus:border-transparent font-mono text-sm"
              autoComplete="off"
              spellCheck={false}
              disabled={isScanning}
            />
            <p className="mt-1 text-xs text-gray-500">
              Paste your stealth address to auto-fill the spend public key below.
            </p>
          </div>

          {/* Scan Secret Input */}
          <div>
            <label className="block text-sm font-medium text-gray-700 mb-1">
              Scan Secret (64 hex characters)
            </label>
            <input
              type="password"
              value={scanSecret}
              onChange={(e) => {
                setScanSecret(e.target.value);
                setInputError(null);
              }}
              placeholder="Enter your scan_secret..."
              className="w-full px-4 py-2 border border-gray-300 rounded-lg focus:ring-2 focus:ring-purple-500 focus:border-transparent font-mono text-sm"
              autoComplete="off"
              spellCheck={false}
              disabled={isScanning}
            />
            <p className="mt-1 text-xs text-gray-500">
              Private key for scanning. Get it from your wallet's stealth key
              export.
            </p>
          </div>

          {/* Spend Pubkey Input */}
          <div>
            <label className="block text-sm font-medium text-gray-700 mb-1">
              Spend Public Key (64 hex characters)
              {stealthAddress && spendPubkey && (
                <span className="ml-2 text-green-600 text-xs font-normal">
                  (auto-filled from address)
                </span>
              )}
            </label>
            <input
              type="text"
              value={spendPubkey}
              onChange={(e) => {
                setSpendPubkey(e.target.value);
                setInputError(null);
              }}
              placeholder="Enter your spend_pubkey or paste address above..."
              className="w-full px-4 py-2 border border-gray-300 rounded-lg focus:ring-2 focus:ring-purple-500 focus:border-transparent font-mono text-sm"
              autoComplete="off"
              spellCheck={false}
              disabled={isScanning}
            />
            <p className="mt-1 text-xs text-gray-500">
              Public key from your stealth address. This is NOT secret.
            </p>
          </div>

          {inputError && (
            <div className="p-3 bg-red-50 border border-red-200 rounded-lg text-red-700 text-sm">
              {inputError}
            </div>
          )}

          {/* Action Buttons */}
          <div className="flex gap-3">
            <button
              onClick={handleScan}
              disabled={isScanning || !scanSecret || !spendPubkey}
              className="flex-1 py-3 bg-purple-600 text-white rounded-lg hover:bg-purple-700 transition-colors disabled:opacity-50 disabled:cursor-not-allowed font-medium"
            >
              {isScanning ? "Scanning..." : "Start Secure Scan"}
            </button>
            {isScanning && (
              <button
                onClick={handleStop}
                className="px-6 py-3 bg-red-500 text-white rounded-lg hover:bg-red-600 transition-colors font-medium"
              >
                Stop
              </button>
            )}
          </div>
        </div>

        {/* Progress Bar */}
        {(isScanning || progress.status === "completed") && (
          <div className="mb-6">
            <div className="h-2 bg-gray-200 rounded-full overflow-hidden">
              <div
                className={`h-full transition-all duration-300 ${
                  progress.status === "completed"
                    ? "bg-green-500"
                    : "bg-purple-600"
                }`}
                style={{
                  width: isScanning ? "100%" : "100%",
                  animation: isScanning ? "pulse 1.5s infinite" : "none",
                }}
              />
            </div>
            <div className="mt-2 flex justify-between text-sm text-gray-600">
              <span>Scanned: {progress.scanned.toLocaleString()} outputs</span>
              <span>Found: {progress.matches} matches</span>
            </div>
          </div>
        )}

        {/* Results */}
        {progress.status === "completed" && (
          <>
            {myOutputs.length > 0 ? (
              <div>
                <div className="flex items-center justify-between mb-4">
                  <h2 className="text-xl font-bold">
                    Your Stealth Outputs ({myOutputs.length})
                  </h2>
                  <div className="text-right">
                    <div className="text-sm text-gray-500">Total Balance</div>
                    <div className="text-2xl font-bold text-green-600">
                      {formatAmount(totalBalance)} QAS
                    </div>
                    <div className="text-xs text-gray-400">
                      (unspent outputs only)
                    </div>
                  </div>
                </div>

                <div className="space-y-3">
                  {myOutputs.map((output) => (
                    <div
                      key={`${output.transaction_id}-${output.output_index}`}
                      className="relative"
                    >
                      <StealthOutputCard
                        output={output}
                        showBlockInfo={true}
                        showTxLink={true}
                      />
                      {/* Blinding Factor - needed for spending */}
                      <div className="mt-2 p-2 bg-amber-50 border border-amber-200 rounded text-xs">
                        <div className="flex items-center justify-between">
                          <span className="text-amber-700 font-medium">
                            Blinding Factor (save for spending):
                          </span>
                          <button
                            onClick={() =>
                              navigator.clipboard.writeText(output.blinding_factor)
                            }
                            className="text-amber-600 hover:text-amber-800"
                          >
                            Copy
                          </button>
                        </div>
                        <code className="block mt-1 text-amber-900 break-all">
                          {output.blinding_factor}
                        </code>
                      </div>
                    </div>
                  ))}
                </div>
              </div>
            ) : (
              <div className="text-center py-8 text-gray-500">
                <p className="text-lg mb-2">No outputs found</p>
                <p className="text-sm">
                  No stealth outputs on the blockchain belong to this key pair.
                  Make sure you entered the correct scan_secret and
                  spend_pubkey.
                </p>
              </div>
            )}
          </>
        )}

        {progress.status === "idle" && (
          <div className="text-center py-8 text-gray-500">
            <p className="text-lg mb-2">Enter your keys to start scanning</p>
            <p className="text-sm">
              Your scan_secret is required to check ownership of stealth
              outputs. It will be used only locally in your browser.
            </p>
          </div>
        )}
      </div>

      {/* How It Works */}
      <div className="mt-6 p-4 bg-purple-50 rounded-lg border border-purple-200">
        <h3 className="font-semibold text-purple-800 mb-2">How It Works</h3>
        <ol className="text-sm text-purple-700 space-y-2 list-decimal list-inside">
          <li>
            You enter your <strong>scan_secret</strong> (private) and{" "}
            <strong>spend_pubkey</strong> (public from your stealth address)
          </li>
          <li>
            The browser fetches ALL stealth outputs from the blockchain (public
            data)
          </li>
          <li>
            For each output, we compute <code>view_tag</code> using ECDH with
            your scan_secret
          </li>
          <li>
            Outputs that match the view_tag (1 in 256) are fully verified for
            ownership
          </li>
          <li>
            Found outputs are displayed with their{" "}
            <strong>blinding_factor</strong> (needed for spending)
          </li>
        </ol>
        <p className="mt-3 text-xs text-purple-600">
          <strong>Privacy:</strong> The server never learns which outputs belong
          to you. All filtering happens in your browser.
        </p>
      </div>

      <FooterHelper>
        Secure client-side stealth scanning. Your keys never leave your browser.
      </FooterHelper>

      <style>{`
        @keyframes pulse {
          0%, 100% { opacity: 1; }
          50% { opacity: 0.6; }
        }
      `}</style>
    </div>
  );
}
