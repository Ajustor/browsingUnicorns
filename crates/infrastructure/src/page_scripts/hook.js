// Where the browser's answers and events come in, for the scripts it runs in
// this document. Wrapped (see `hook.rs`) in a strict function that defines
// KEY and returns what is below: a page function called from here cannot walk
// back to it. What the page may replace (Map.prototype, Array.prototype, a
// setter on Object.prototype) is not used: it would see the channels go by.

const channels = Object.create(null);
const listeners = Object.create(null);
const done = Object.create(null);
let scripts = 0;
let listening = 0;
// A page's frames run the same scripts and get the same answers: each
// document takes its own only.
const here = Math.random();

const hook = Object.freeze({
  __proto__: null,
  // The channel of a script in this document; its answers go to `f`.
  register(ch, f) {
    const own = ch + "-" + here + "-" + scripts++;
    channels[own] = f;
    return own;
  },
  // Hands the events of extension `owner` to `f`.
  listen(ch, owner, f) {
    if (ch in channels) listeners[listening++] = { owner, f };
  },
  // True the first time only: what the scripts here do once between them.
  once(what) {
    if (what in done) return false;
    return (done[what] = true);
  },
  // An answer goes to its channel, an event to every script of the
  // extension it is for.
  deliver(msg) {
    if (msg.event === undefined) {
      const to = channels[msg.ch];
      if (to) to(msg);
      return;
    }
    const last = listening;
    let left = 0;
    for (let i = 0; i < last; i++) if (listeners[i].owner === msg.owner) left++;
    // A message reaches every script of the extension in the page: the
    // first answer wins, "no answer" only once none of them has one.
    if (msg.event === "message") msg.answer = { left, done: false };
    for (let i = 0; i < last; i++) if (listeners[i].owner === msg.owner) (0, listeners[i].f)(msg);
  },
});

const open = (key) => (key === KEY ? hook : undefined);
return open;
