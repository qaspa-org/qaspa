/** Stop the fixture even if Chromium shutdown fails, and bound shutdown hangs. */
export async function closeBrowserFixture(browser, closeServer, timeoutMs = 15_000) {
  let phase = "browser";
  const watchdog = setTimeout(() => {
    console.error(`Browser E2E cleanup timed out while closing ${phase}`);
    process.exit(1);
  }, timeoutMs);
  try {
    try {
      await browser?.close();
    } finally {
      phase = "fixture server";
      await closeServer();
    }
  } finally {
    clearTimeout(watchdog);
  }
}
