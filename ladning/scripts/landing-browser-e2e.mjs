import assert from "node:assert/strict";
import { writeFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { evidenceDirectory } from "./evidence-dir.mjs";
import { chromium } from "playwright-core";
import { startServer } from "./serve-export.mjs";
import { dagFixture } from "./dag-fixture.mjs";

const { url, close } = await startServer({dagSource: async () => ({status:200,body:dagFixture()})});
const out = await evidenceDirectory("landing");
const evidence = [];
const browser = await chromium.launch({ headless: true, args: ["--use-gl=angle", "--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });

async function inspect(page, label) {
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));
  page.on("console", message => { if (message.type() === "error") errors.push(message.text()); });
  page.on("response", response => { if (response.status() >= 400) errors.push(response.status() + " " + response.url()); });
  page.on("request", request => {
    if (/^https?:/.test(request.url()) && !request.url().startsWith(url + "/")) errors.push("External request: " + request.url());
  });
  page.setDefaultTimeout(20_000);
  console.log("Inspecting " + label);
  await page.goto(url, { waitUntil: "networkidle" });
  await page.locator("h1").waitFor();
  await page.locator('#live-blockdag .qaspa-dag__status[data-status="live"]').waitFor();
  await page.locator("#live-blockdag").scrollIntoViewIfNeeded();
  const graph=page.locator('canvas[data-engine="kaspa-graph-inspector"][data-rendered-graph]');
  await graph.waitFor({timeout:30_000});
  const data=JSON.parse(await graph.getAttribute("data-rendered-graph"));
  const expected=dagFixture();
  assert.deepEqual(data.hashes,expected.blocks.map(b=>b.hash).sort());
  assert.deepEqual(data.edges,expected.blocks.flatMap(b=>b.parents.map(p=>p+":"+b.hash)).sort());
  assert.equal(await page.getByRole("link",{name:"Explore BlockDAG"}).getAttribute("href"),"/dag/");
  assert.match(await page.locator("h1").innerText(), /quantum era/);
  const broken = await page.evaluate(() => [...document.querySelectorAll('a[href^="#"]')].map(a => a.getAttribute("href")).filter(href => href !== "#" && !document.getElementById(href.slice(1))));
  assert.deepEqual(broken, [], label + ": broken anchors");
  assert.equal(await page.locator("video, mux-player, iframe").count(), 0, label + ": unexpected video");
  assert.equal(await page.getByRole("button", { name: /play.*video/i }).count(), 0);
  const headings = await page.locator("h1,h2,h3").allTextContents();
  assert(headings.every(h => !h.trim().endsWith(".")), label + ": heading with period");
  assert(!/ReviewRouter|OpenCodeReview|AI code review/i.test(await page.locator("body").innerText()), label + ": donor copy leaked");
  return errors;
}

async function capture(page, name) {
  console.log("Capturing " + name);
  // Trigger intersection-driven entrance animations.
  for (const section of await page.locator("main section").all()) {
    await section.scrollIntoViewIfNeeded();
    await page.waitForTimeout(180);
  }
  // decode() on an offscreen lazy image can remain pending indefinitely.
  // Force eager loading in this screenshot session only; production stays lazy.
  await page.evaluate(async () => {
    const images = [...document.images];
    for (const image of images) image.loading = "eager";
    let timer;
    try {
      await Promise.race([
        Promise.all([document.fonts.ready, ...images.map(image => image.decode())]),
        new Promise((_, reject) => { timer = setTimeout(() => reject(new Error("Visual assets did not decode within 15 seconds")), 15_000); }),
      ]);
    } finally { clearTimeout(timer); }
    window.scrollTo({ top: 0, behavior: "instant" });
  });
  await page.waitForTimeout(450);
  const dimensions = await page.evaluate(() => ({ width: innerWidth, document: document.documentElement.scrollWidth }));
  if (dimensions.document > dimensions.width + 1) {
    const overflowing = await page.evaluate(() => [...document.querySelectorAll("body *")]
      .map(el => ({ tag: el.tagName, className: el.getAttribute("class"), right: Math.round(el.getBoundingClientRect().right), width: Math.round(el.getBoundingClientRect().width), scroll: el.scrollWidth, client: el.clientWidth }))
      .filter(el => el.right > innerWidth + 1).sort((a,b) => b.right-a.right).slice(0,12));
    console.error("Overflow candidates:", JSON.stringify(overflowing));
    await page.screenshot({ path: fileURLToPath(new URL(name + "-overflow.png", out)), fullPage: true });
  }
  assert(dimensions.document <= dimensions.width + 1, name + ": horizontal overflow " + JSON.stringify(dimensions));
  const failedImages = await page.evaluate(() => [...document.images].filter(i => !i.complete || !i.naturalWidth).map(i => i.src));
  assert.deepEqual(failedImages, []);
  await page.screenshot({ path: fileURLToPath(new URL(name + "-hero.png", out)), animations: "disabled" });
  // Full-page compositing includes the software-rendered WebGL hero. Its
  // capture deadline is separate from the interaction/assertion deadline.
  await page.screenshot({ path: fileURLToPath(new URL(name + "-full.png", out)), fullPage: true, animations: "disabled", timeout: 90_000 });
  evidence.push({ name, ...dimensions });
  console.log("Captured " + name, dimensions);
}

try {
  for (const [device, viewport] of [["desktop", { width: 1440, height: 1000 }], ["mobile", { width: 390, height: 844 }]]) {
    const context = await browser.newContext({ viewport, deviceScaleFactor: 1, colorScheme: "dark" });
    const page = await context.newPage();
    const errors = await inspect(page, device);
    await capture(page, device + "-dark");
    const faq = page.getByRole("button", { name: "What makes Qaspa different?" });
    await faq.click();
    assert.equal(await faq.getAttribute("aria-expanded"), "true");
    await faq.click();
    assert.equal(await faq.getAttribute("aria-expanded"), "false");
    await page.getByRole("button", { name: "Dark theme" }).click();
    await page.waitForFunction(() => document.documentElement.dataset.theme === "light");
    await page.reload({ waitUntil: "networkidle" });
    await page.waitForFunction(() => document.documentElement.dataset.theme === "light");
    await capture(page, device + "-light");
    await page.getByRole("button", { name: "Light theme" }).click();
    await page.waitForFunction(() => document.documentElement.dataset.themePreference === "system");
    assert.deepEqual(errors, [], device + ": browser errors");
    await context.close();
  }
  // Keep early focus/scroll from changing the animation history of the visual
  // capture documents. Both viewport profiles still exercise keyboard access.
  for (const [device, viewport] of [["desktop", { width: 1440, height: 1000 }], ["mobile", { width: 390, height: 844 }]]) {
    const keyboard = await browser.newContext({viewport, colorScheme:"dark"});
    try {
      const page = await keyboard.newPage();
      const errors = await inspect(page, device + "-keyboard");
      const report = page.getByRole("link", { name: "Read the report" });
      await report.focus();
      assert(await report.evaluate(link => {
        if (document.activeElement !== link) return false;
        for (let element=link; element; element=element.parentElement) {
          const style=getComputedStyle(element);
          if (style.visibility==="hidden"||style.display==="none"||Number(style.opacity)===0) return false;
        }
        return true;
      }), "focused evidence report is visible without waiting for scroll animation");
      // Reach the FAQ before the scroll-reveal has had a chance to finish.
      const earlyFaq = page.getByRole("button", { name: "What makes Qaspa different?" });
      await earlyFaq.focus();
      assert(await earlyFaq.evaluate(button => {
        const item = button.closest(".home-faq-item");
        return document.activeElement === button && item &&
          getComputedStyle(item).transform === "none" && Number(getComputedStyle(item).opacity) > 0;
      }), "keyboard-focused FAQ is immediately revealed");
      await page.keyboard.press("Enter");
      assert.equal(await earlyFaq.getAttribute("aria-expanded"), "true");
      await page.keyboard.press("Enter");
      assert.equal(await earlyFaq.getAttribute("aria-expanded"), "false");
      assert.deepEqual(errors, [], device + ": keyboard browser errors");
    } finally {
      await keyboard.close();
    }
  }
  const context = await browser.newContext({ viewport: { width: 1280, height: 800 }, reducedMotion: "reduce" });
  const page = await context.newPage();
  const errors = await inspect(page, "reduced-motion");
  assert.equal(await page.locator(".rr-home-hero__squares canvas").count(), 0);
  assert.equal(await page.locator(".swarm-cursor").count(), 0);
  assert.equal(await page.locator(".rr-home-evidence").count(), 1);
  assert(await page.getByRole("link", { name: "Read the report" }).isVisible(), "evidence remains accessible with reduced motion");
  // Force the existing flex layout to wrap, independent of font availability.
  // The selected pill must cover exactly its active link, never another row.
  const wrappedNav = page.getByRole("navigation", { name: "Primary navigation" }).locator(".qaspa-nav__links");
  await wrappedNav.evaluate(el => { el.style.width = "180px"; el.style.flexShrink = "0"; });
  assert(await wrappedNav.evaluate(el => new Set([...el.querySelectorAll("a")].map(a => a.offsetTop)).size > 1), "navigation actually wraps");
  await wrappedNav.getByRole("link", { name: "FAQ", exact: true }).click();
  await page.waitForFunction(() => {
    const active = document.querySelector('nav[aria-label="Primary navigation"] a[aria-current="location"]');
    const pill = active?.parentElement?.querySelector(".qaspa-nav__pill");
    if (!active || active.textContent !== "FAQ" || !pill || Number(getComputedStyle(pill).opacity) !== 1) return false;
    const a = active.getBoundingClientRect(), p = pill.getBoundingClientRect();
    return Math.abs(a.top-p.top)<1 && Math.abs(a.left-p.left)<1 &&
      Math.abs(a.width-p.width)<1 && Math.abs(a.height-p.height)<1;
  });
  assert.deepEqual(errors, []);
  await context.close();
  const withoutJS = await browser.newContext({javaScriptEnabled:false, viewport:{width:1440,height:1000}});
  const staticPage = await withoutJS.newPage();
  await staticPage.goto(url);
  const hidden = await staticPage.evaluate(()=>[...document.querySelectorAll(".fold-text-piece, .rr-home-compare h2, .rr-home-compare__col, .rr-home-evidence h2")].filter(el=>{
    for(let node=el;node;node=node.parentElement){
      const style=getComputedStyle(node);
      if(style.visibility==="hidden"||Number(style.opacity)===0||style.display==="none")return true;
    }
    return false;
  }).length);
  assert.equal(hidden,0,"server content visible without JS");
  assert.equal(await staticPage.getByRole("navigation",{name:"Primary navigation"}).getByRole("link",{name:"Protocol",exact:true}).getAttribute("href"),"#protocol");
  await withoutJS.close();
  const denied = await browser.newContext({reducedMotion:"reduce",colorScheme:"dark",viewport:{width:1440,height:1000}});
  await denied.addInitScript(()=>{Object.defineProperty(window,"localStorage",{configurable:true,get(){throw new DOMException("denied","SecurityError");}});});
  const themePage=await denied.newPage();
  await themePage.goto(url);
  await themePage.getByRole("button",{name:"Dark theme"}).click();
  await themePage.getByRole("button",{name:"Light theme"}).click();
  await themePage.emulateMedia({colorScheme:"light"});
  await themePage.waitForFunction(()=>document.documentElement.dataset.theme==="light"&&document.documentElement.dataset.themePreference==="system");
  const nav=themePage.getByRole("navigation",{name:"Primary navigation"}).getByRole("link",{name:"Protocol",exact:true});
  await nav.focus();
  await themePage.keyboard.press("Enter");
  await themePage.waitForURL("**/#protocol");
  await denied.close();
  await writeFile(new URL("result.json", out), JSON.stringify({ result: "PASS", captures: evidence, checks: ["anchors", "video disabled", "headings", "donor copy", "responsive overflow", "images", "FAQ", "theme persistence and system", "reduced motion", "browser console", "no external requests"] }, null, 2));
  console.log("Landing browser E2E PASS", evidence);
} finally {
  await browser.close();
  await close();
}
