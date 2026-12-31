// What the tests run page scripts in, with node: a document's realm of its
// own (`vm`), with the little of a page they use. Not shipped.

const vm = require("vm");
const assert = require("assert");

// A document at `url`, before anything ran in it.
function openPage(url, { top } = {}) {
  const context = vm.createContext({});
  const page = {
    // What its scripts posted to the browser, read.
    sent: [],
    styles: [],
    run: (code) => vm.runInContext(code, context),
    // Every name on `window`, as a page would list them.
    names: () => page.run("Reflect.ownKeys(window).map(String)"),
  };
  context.__post = (text) => page.sent.push(JSON.parse(text));
  context.__style = (css) => page.styles.push(css);
  context.__top = top || null;
  page.run(`{
    const post = __post, style = __style, above = __top;
    for (const name of ["__post", "__style", "__top"]) delete globalThis[name];
    globalThis.window = globalThis;
    globalThis.top = above || globalThis;
    const { href, protocol, hostname, origin, pathname } = ${JSON.stringify(plain(new URL(url)))};
    globalThis.location = { href, protocol, hostname, origin, pathname };
    globalThis.chrome = { webview: { postMessage: post } };
    globalThis.BUBridge = { call: post };
    globalThis.ipc = { postMessage: post };
    globalThis.navigator = { language: "en-US", userAgent: "", platform: "Win32" };
    globalThis.fetch = function fetch() {};
    globalThis.addEventListener = () => {};
    globalThis.setTimeout = (f) => f();
    globalThis.console = { log() {}, warn() {}, error() {}, info() {} };
    globalThis.HTMLInputElement = class { set value(v) { this.native = v; } get value() { return this.native; } };
    globalThis.HTMLTextAreaElement = class {};
    globalThis.HTMLSelectElement = class {};
    globalThis.HTMLVideoElement = class { playbackRate = 1; muted = false; };
    globalThis.Event = class {
      constructor(type, init) { Object.assign(this, { type, defaultPrevented: false }, init); }
      preventDefault() { if (this.cancelable) this.defaultPrevented = true; }
    };
    globalThis.document = {
      listeners: [],
      readyState: "complete",
      title: "",
      documentElement: { appendChild: (e) => style(e.textContent) },
      createElement: () => ({}),
      querySelector: () => null,
      querySelectorAll: () => [],
      addEventListener(type, f) { this.listeners.push({ type, f }); },
      dispatchEvent(e) {
        for (const l of [...this.listeners]) if (l.type === e.type) l.f(e);
        return !e.defaultPrevented;
      },
    };
  }`);
  return page;
}

function plain({ href, protocol, hostname, origin, pathname }) {
  return { href, protocol, hostname, origin, pathname };
}

// Lets the promises settle.
const settle = () => new Promise((done) => setImmediate(done));
