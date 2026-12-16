#!/usr/bin/env node
// Automatic playtester, driver: loads the browser build, plays a scenario and
// writes raw data (screenshots, frame timestamps, console, perf lines) to the
// output folder. tools/playtest/analyze.py turns that into the report.
// Design and thresholds: docs/playtester.md.
//
//   node tools/playtest/run.mjs --dist web/dist --scenario match --out playtest/main
//   node tools/playtest/run.mjs --url https://lucapaganin.github.io/aoe2-rs/pr-17/ --out playtest/pr17
//
// Needs the `playwright` package (NODE_PATH=$(npm root -g) if installed globally).
import { createRequire } from "node:module";
import http from "node:http";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

// ESM ignores NODE_PATH, so resolve playwright through require (global installs).
const { chromium } = createRequire(import.meta.url)("playwright");

const argv = process.argv.slice(2);
const opt = (name, def) => {
  const i = argv.indexOf("--" + name);
  return i >= 0 ? argv[i + 1] : def;
};
const flag = (name) => argv.includes("--" + name);

const out = path.resolve(opt("out", "playtest/run"));
const scenarioName = opt("scenario", "match");
const seconds = Number(opt("seconds", "60"));
const viewport = { width: Number(opt("width", "1280")), height: Number(opt("height", "720")) };
const wantVideo = flag("video");

const MIME = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm" };

function serve(dir) {
  const server = http.createServer((req, res) => {
    let p = decodeURIComponent(req.url.split("?")[0]);
    if (p.endsWith("/")) p += "index.html";
    const file = path.join(dir, p);
    if (!file.startsWith(dir) || !fs.existsSync(file)) {
      res.writeHead(404).end();
      return;
    }
    res.writeHead(200, { "content-type": MIME[path.extname(file)] || "application/octet-stream" });
    fs.createReadStream(file).pipe(res);
  });
  return new Promise((ok) => server.listen(0, "127.0.0.1", () => ok(server)));
}

// Collected inside the page: one timestamp per animation frame, plus the
// moment the loading message disappears (first painted game frame).
const INIT = () => {
  window.__pt = { frames: [], firstFrame: null, t0: performance.now(), heap: [] };
  const tick = (t) => {
    window.__pt.frames.push(t);
    if (window.__pt.firstFrame === null && !document.getElementById("loading")) {
      window.__pt.firstFrame = t;
    }
    if (window.__pt.frames.length % 120 === 0 && performance.memory) {
      window.__pt.heap.push(performance.memory.usedJSHeapSize);
    }
    requestAnimationFrame(tick);
  };
  requestAnimationFrame(tick);
};

// Fixed by the map generator (mapgen::skirmish): town halls and map size.
const HOME0 = [15.5, 15.5];
const HOME1 = [80.5, 80.5];
const MID = [48, 48];
const MAP_TILES = 96;

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// Scenarios: a query string for the client and a script of timed actions.
// `shot(name)` takes a screenshot; `key`/`wheel` drive the camera like a player.
const SCENARIOS = {
  // A real game, AI against AI, watched at 4x with fog on: the common case.
  match: {
    query: "seed=7&spectate&speed=3&zoom=1&mute&perf",
    async script(g) {
      const t = seconds;
      await g.mouseToCentre();
      await g.waitUntil(t * 0.1);
      await g.shot("match-home0-z1-early");
      await g.waitUntil(t * 0.35);
      await g.shot("match-home0-z1-mid");
      // Zoom in like a player would (mouse wheel) and look at the same base.
      await g.wheel(-6);
      await g.minimap(HOME0);
      await g.waitUntil(t * 0.5);
      await g.shot("match-home0-z2");
      // Jump to the other base and to the middle with minimap clicks.
      await g.minimap(HOME1);
      await g.waitUntil(t * 0.65);
      await g.shot("match-home1-z2");
      await g.wheel(6);
      await g.minimap(MID);
      await g.waitUntil(t * 0.85);
      await g.shot("match-mid-z1");
      await g.waitUntil(t);
    },
  },
  // Every unit (8 facings, both teams), building and resource node on a flat
  // map, one page load per view so the camera is exact (see client scene.rs).
  gallery: {
    query: "scene=gallery&mute&perf",
    views: [
      ["units-blue-z1", 1, [19, 7.5]],
      ["units-red-z1", 1, [19, 21.5]],
      ["units-blue-a-z2", 2, [13, 6]],
      ["units-blue-b-z2", 2, [13, 11]],
      ["units-red-a-z2", 2, [13, 20]],
      ["units-red-b-z2", 2, [13, 25]],
      ["units-soldier-z2.5", 2.5, [9, 5]],
      ["buildings-blue-z1", 1, [19, 36]],
      ["buildings-red-z1", 1, [19, 48]],
      ["buildings-blue-z2", 2, [10, 34]],
      ["nodes-z1", 1, [19, 60]],
      ["nodes-z2", 2, [10, 58]],
    ],
    async script(g) {
      for (const [name, zoom, look] of g.scenario.views) {
        await g.load(`scene=gallery&mute&perf&zoom=${zoom}&look=${look.join(",")}`);
        await g.waitFrames(90);
        await g.shot("gallery-" + name);
      }
    },
  },
  // Workers at work: a real match (AI against AI, fixed seed) with the camera
  // parked on the home base, then bursts of screenshots a fraction of a second
  // apart. analyze.py cuts the same crop out of each burst frame and checks
  // that the worker pose really changes (chop/mine/build cycle) and that the
  // sprite is not just rocking. `--look X,Y` and `--zoom Z` move the camera.
  work: {
    query: `seed=7&spectate&speed=2&zoom=${opt("zoom", "2")}&look=${opt("look", "20,19")}&mute&perf`,
    async script(g) {
      await g.mouseToCentre();
      for (const [name, at] of [["early", 0.25], ["later", 0.7]]) {
        await g.waitUntil(seconds * at);
        await g.burst("work-" + name, Number(opt("burst", "16")), Number(opt("gap", "70")));
      }
      await g.waitUntil(seconds);
    },
  },
  // Worst case: hundreds of soldiers per side fighting, everything visible.
  stress: {
    query: `seed=7&spectate&mute&perf&zoom=1&stress=${opt("stress", "300")}`,
    async script(g) {
      await g.mouseToCentre();
      await g.waitUntil(seconds * 0.3);
      await g.shot("stress-z1");
      await g.wheel(8);
      await g.waitUntil(seconds * 0.6);
      await g.shot("stress-z05");
      await g.waitUntil(seconds);
    },
  },
};

async function main() {
  const scenario = SCENARIOS[scenarioName];
  if (!scenario) throw new Error(`unknown scenario ${scenarioName}; have ${Object.keys(SCENARIOS)}`);
  fs.mkdirSync(path.join(out, "shots"), { recursive: true });

  let base = opt("url");
  let server = null;
  if (!base) {
    const dist = path.resolve(opt("dist", fileURLToPath(new URL("../../web/dist", import.meta.url))));
    if (!fs.existsSync(path.join(dist, "index.html"))) throw new Error(`no build in ${dist}; run ./web/build.sh`);
    server = await serve(dist);
    base = `http://127.0.0.1:${server.address().port}/`;
  }
  const url = base + (base.includes("?") ? "&" : "?") + (opt("query") ?? scenario.query);

  const browser = await chromium.launch({
    args: ["--use-gl=angle", "--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"],
  });
  const ctx = await browser.newContext({
    viewport,
    deviceScaleFactor: 1,
    ...(wantVideo ? { recordVideo: { dir: path.join(out, "clips"), size: viewport } } : {}),
  });
  const page = await ctx.newPage();
  await page.addInitScript(INIT);

  const consoleLines = [];
  const errors = [];
  page.on("console", (m) => consoleLines.push(`[${m.type()}] ${m.text()}`));
  page.on("pageerror", (e) => {
    errors.push(String(e));
    consoleLines.push(`[pageerror] ${e}`);
  });

  const started = Date.now();
  const shots = [];
  const g = {
    waitUntil: async (s) => {
      const ms = s * 1000 - (Date.now() - started);
      if (ms > 0) await sleep(ms);
    },
    shot: async (name) => {
      const file = `shots/${name}.png`;
      await page.screenshot({ path: path.join(out, file) });
      shots.push({ name, file, at: (Date.now() - started) / 1000 });
    },
    // A quick series of screenshots (a frame strip) `gap` ms apart.
    burst: async (name, n, gap) => {
      for (let i = 0; i < n; i++) {
        await g.shot(`${name}-${String(i).padStart(2, "0")}`);
        await sleep(gap);
      }
    },
    // Click on the minimap at a world tile: the camera jumps there.
    minimap: async ([x, y]) => {
      const left = viewport.width - 150 - 10;
      const top = viewport.height - 150 - 10;
      await page.mouse.click(left + (x / MAP_TILES) * 150, top + (y / MAP_TILES) * 150);
      await page.mouse.move(viewport.width / 2, viewport.height / 2);
    },
    mouseToCentre: () => page.mouse.move(viewport.width / 2, viewport.height / 2),
    wheel: async (clicks) => {
      for (let i = 0; i < Math.abs(clicks); i++) {
        await page.mouse.wheel(0, Math.sign(clicks) * 100);
        await sleep(60);
      }
    },
    pan: async (key, ms) => {
      await page.keyboard.down(key);
      await sleep(ms);
      await page.keyboard.up(key);
    },
  };

  g.scenario = scenario;
  g.load = async (query) => {
    await page.goto(base + (base.includes("?") ? "&" : "?") + query);
    // A mouse at (0,0) scrolls the camera to the corner (edge scrolling).
    await g.mouseToCentre();
    await page.waitForFunction(() => window.__pt.firstFrame !== null, null, { timeout: 60000 });
  };
  g.waitFrames = (n) =>
    page.evaluate((n) => new Promise((res) => {
      let k = 0;
      const f = () => (++k >= n ? res() : requestAnimationFrame(f));
      requestAnimationFrame(f);
    }), n);
  if (scenario.views) {
    await scenario.script(g);
  } else {
    await page.goto(url);
    await g.mouseToCentre();
    await scenario.script(g);
  }

  const raw = await page.evaluate(() => window.__pt);
  const data = {
    url,
    scenario: scenarioName,
    seconds,
    viewport,
    t0: raw.t0,
    firstFrame: raw.firstFrame,
    frames: raw.frames,
    heap: raw.heap,
    shots,
    errors,
    userAgent: await page.evaluate(() => navigator.userAgent),
  };
  fs.writeFileSync(path.join(out, "raw.json"), JSON.stringify(data));
  fs.writeFileSync(path.join(out, "console.log"), consoleLines.join("\n") + "\n");
  await ctx.close();
  await browser.close();
  server?.close();
  console.log(`raw data in ${out} (${raw.frames.length} frames, ${shots.length} shots, ${errors.length} errors)`);
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
