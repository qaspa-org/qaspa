import { useCallback, useEffect, useState } from "react";

export interface HistoryPoint {
  timestamp: number;
  value: number;
}

export interface FeeHistoryPoint {
  timestamp: number;
  low: number;
  normal: number;
  high: number;
}

const MAX_HISTORY_POINTS = 100;
const MAX_HISTORY_AGE_MS = 24 * 60 * 60 * 1000; // 24 hours

function loadHistory<T>(key: string): T[] {
  if (typeof window === "undefined") return [];
  try {
    const stored = localStorage.getItem(key);
    if (!stored) return [];
    const data = JSON.parse(stored) as T[];
    return data;
  } catch {
    return [];
  }
}

function saveHistory<T extends { timestamp: number }>(key: string, data: T[]): void {
  if (typeof window === "undefined") return;
  try {
    const now = Date.now();
    const filtered = data
      .filter((point) => now - point.timestamp < MAX_HISTORY_AGE_MS)
      .slice(-MAX_HISTORY_POINTS);
    localStorage.setItem(key, JSON.stringify(filtered));
  } catch {
    // localStorage full or unavailable
  }
}

export function useAnalyticsHistory(
  key: string,
  fetcher: () => Promise<number>,
  intervalMs: number
): { data: HistoryPoint[]; isLoading: boolean; latestValue: number | null } {
  const [data, setData] = useState<HistoryPoint[]>([]);
  const [isLoading, setIsLoading] = useState(false);
  const [latestValue, setLatestValue] = useState<number | null>(null);

  const fetchAndStore = useCallback(async () => {
    setIsLoading(true);
    try {
      const value = await fetcher();
      const now = Date.now();

      setData((prev) => {
        const newData = [...prev, { timestamp: now, value }];
        saveHistory(key, newData);
        return newData.slice(-MAX_HISTORY_POINTS);
      });
      setLatestValue(value);
    } catch {
      // Ignore fetch errors, keep existing data
    } finally {
      setIsLoading(false);
    }
  }, [key, fetcher]);

  useEffect(() => {
    setData(loadHistory<HistoryPoint>(key));
    fetchAndStore();
    const interval = setInterval(fetchAndStore, intervalMs);
    return () => clearInterval(interval);
  }, [fetchAndStore, intervalMs, key]);

  return { data, isLoading, latestValue };
}

export function useFeeHistory(
  key: string,
  fetcher: () => Promise<{ low: number; normal: number; high: number }>,
  intervalMs: number
): { data: FeeHistoryPoint[]; isLoading: boolean } {
  const [data, setData] = useState<FeeHistoryPoint[]>([]);
  const [isLoading, setIsLoading] = useState(false);

  const fetchAndStore = useCallback(async () => {
    setIsLoading(true);
    try {
      const { low, normal, high } = await fetcher();
      const now = Date.now();

      setData((prev) => {
        const newData = [...prev, { timestamp: now, low, normal, high }];
        saveHistory(key, newData);
        return newData.slice(-MAX_HISTORY_POINTS);
      });
    } catch {
      // Ignore fetch errors
    } finally {
      setIsLoading(false);
    }
  }, [key, fetcher]);

  useEffect(() => {
    setData(loadHistory<FeeHistoryPoint>(key));
    fetchAndStore();
    const interval = setInterval(fetchAndStore, intervalMs);
    return () => clearInterval(interval);
  }, [fetchAndStore, intervalMs, key]);

  return { data, isLoading };
}
