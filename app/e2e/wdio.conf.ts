// WebdriverIO against the debug app through tauri-driver (CAS-DOC-62 §8,
// following Tauri's WebDriver guide). The CI job builds the app first and runs
// this inside one `xvfb-run`, so the display exists before the driver.

import { type ChildProcess, spawn } from "node:child_process";
import { mkdirSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const out = path.join(here, "out");

let tauriDriver: ChildProcess | undefined;
let exiting = false;

function closeTauriDriver(): void {
  exiting = true;
  tauriDriver?.kill();
  tauriDriver = undefined;
}

export const config: WebdriverIO.Config = {
  runner: "local",
  hostname: "127.0.0.1",
  port: 4444,
  specs: ["./specs/**/*.e2e.ts"],
  maxInstances: 1,
  capabilities: [
    {
      "tauri:options": {
        application: path.resolve(here, "../src-tauri/target/debug/cas-app"),
      },
    } as WebdriverIO.Capabilities,
  ],
  logLevel: "info",
  reporters: ["spec"],
  framework: "mocha",
  mochaOpts: {
    ui: "bdd",
    timeout: 60000,
  },

  onPrepare: () => {
    mkdirSync(out, { recursive: true });
  },

  beforeSession: () => {
    tauriDriver = spawn("tauri-driver", ["--native-driver", "/usr/bin/WebKitWebDriver"], {
      stdio: [null, process.stdout, process.stderr],
    });
    tauriDriver.on("error", (error) => {
      console.error("tauri-driver error:", error);
      process.exit(1);
    });
    tauriDriver.on("exit", (code) => {
      if (!exiting) {
        console.error("tauri-driver exited with code:", code);
        process.exit(1);
      }
    });
  },

  afterTest: async (test, _context, { passed }) => {
    if (!passed) {
      const scenario = path.basename(test.file, ".e2e.ts");
      await browser.saveScreenshot(path.join(out, `${scenario}-failed.png`));
    }
  },

  afterSession: () => {
    closeTauriDriver();
  },
};

function onShutdown(fn: () => void): void {
  const cleanup = (): void => {
    try {
      fn();
    } finally {
      process.exit();
    }
  };
  process.on("exit", cleanup);
  process.on("SIGINT", cleanup);
  process.on("SIGTERM", cleanup);
  process.on("SIGHUP", cleanup);
  process.on("SIGBREAK", cleanup);
}

onShutdown(closeTauriDriver);
