//! How the browser answers its scripts in a page: it runs a script there
//! (what a web view posts to a page, the page can listen to as well), which
//! hands the message to the *hook* (`hook.js`) the document's scripts share.
//!
//! The page must not find the hook: a site would recognise the browser by
//! it. It is a top-level `const`, which is in the document's global scope
//! without being a property of `window`: nothing lists it, only its name
//! gives it, and that is random, made from the run's secret. The page cannot
//! replace it either.
//!
//! A script that runs where the hook is not declared (the extensions' own
//! pages, a page loaded before the browser had scripts for it) puts it on
//! `window` under the same name, read-only and not enumerable: that random
//! name can be listed. So the hook has a key as well: with its name alone, a
//! page can neither send the scripts anything nor listen to what they get.

use serde_json::json;

use super::MARKER;
use crate::script_storage::owner_token;

const HOOK: &str = include_str!("hook.js");

/// The hook of the pages of this run.
pub struct Hook {
    name: String,
    /// As a JavaScript string.
    key: String,
}

impl Hook {
    /// From the run's `secret`, as the owners' tokens (these are nobody's:
    /// [`valid_owner`](crate::script_storage::valid_owner) refuses both).
    pub fn new(secret: &str) -> Self {
        Self {
            name: format!("_{}", owner_token(secret, "hook name")),
            key: json!(owner_token(secret, "hook key")).to_string(),
        }
    }

    /// An expression whose value is the hook, for those who have its key.
    fn code(&self) -> String {
        format!(
            "(() => {{\n\"use strict\";\nconst KEY = {};\n{HOOK}\n}})()",
            self.key
        )
    }

    /// The script that declares the hook, to inject before the ones using
    /// it. A second time in a document, it stops at once (a `const` cannot
    /// be declared again): the first hook stays.
    pub fn script(&self) -> String {
        format!("{MARKER}const {} = {};\n", self.name, self.code())
    }

    /// An expression that opens the hook, set up first where it is missing.
    pub fn open(&self) -> String {
        let (name, key) = (&self.name, &self.key);
        format!(
            "typeof {name} === \"function\" ? {name}({key}) : ((open) => {{\n\
             Object.defineProperty(window, \"{name}\", {{ value: open }});\n\
             return open({key});\n}})({})",
            self.code()
        )
    }

    /// The script that hands `message` (a JSON object: an answer, an event)
    /// to a page's scripts; nothing in a page without the hook.
    pub fn deliver(&self, message: &str) -> String {
        let (name, key) = (&self.name, &self.key);
        // Without a prototype: a getter the page put on Object.prototype
        // would be handed the message.
        let message = match message.strip_prefix('{') {
            Some(rest) => format!("{{\"__proto__\":null,{rest}"),
            None => message.to_owned(),
        };
        // Strict: a page function called from there cannot walk back to it
        // and read the key.
        format!("\"use strict\";typeof {name} === \"function\" && {name}({key}).deliver({message})")
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_page::in_node;
    use super::super::{Bridge, wrap};
    use super::*;
    use crate::script_storage::valid_owner;

    /// A script of `owner` that asks the browser its document's address,
    /// notes the answer, and the events of `owner`.
    fn asking(owner: &str) -> String {
        wrap(
            "tok",
            owner,
            Bridge::Ipc,
            &format!(
                "const said = [];\n\
                 send({owner}, \"ask\", {{ at: location.href }}).then((r) => said.push(r));\n\
                 onEvents({owner}, (m) => said.push(m.event));\n\
                 document.said = (document.said || []).concat([said]);",
                owner = json!(owner)
            ),
        )
    }

    /// What the node tests share: the hook's script, one of two extensions,
    /// `answer(m, result)` and `event(owner)` as the browser sends them.
    fn setup() -> String {
        let hook = Hook::new("tok");
        let deliver = hook.deliver("{\"@\":0}");
        let (before, after) = deliver.split_once("\"@\":0").unwrap();
        format!(
            "const hook = {}, a = {}, b = {}, name = {};\
             const deliver = (fields) => {} + JSON.stringify(fields).slice(1, -1) + {};\
             const answer = (m, result) => deliver({{ id: m.id, ch: m.ch, result }});",
            json!(hook.script()),
            json!(asking("ext:a")),
            json!(asking("ext:b")),
            json!(hook.name),
            json!(before),
            json!(after),
        )
    }

    #[test]
    fn its_name_is_random_and_nobody_s_token() {
        let (one, two) = (Hook::new("tok"), Hook::new("other"));
        assert_ne!(one.name, two.name);
        assert_ne!(one.key, two.key);
        assert!(!one.key.contains(&one.name[1..]));
        assert_eq!(one.name, Hook::new("tok").name, "a run keeps its own");
        for text in [one.script(), one.open(), one.deliver("{}")] {
            assert!(!text.contains("tok\""), "never the secret");
        }
        assert!(one.script().starts_with(MARKER));
        assert!(!valid_owner("hook name") && !valid_owner("hook key"));
    }

    #[test]
    fn answers_and_events_reach_their_scripts_only() {
        in_node(&format!(
            "{}
             const top = openPage('https://a.test/'), frame = openPage('https://ad.test/');
             const before = top.names();
             for (const page of [top, frame]) for (const s of [hook, a, b]) page.run(s);
             assert.deepEqual(top.names(), before);
             // The browser answers the tab, and its frames with the same script.
             const all = (script) => {{ for (const page of [top, frame]) page.run(script); }};
             for (const page of [top, frame]) for (const m of page.sent) all(answer(m, m.owner + ' ' + m.at));
             all(deliver({{ event: 'storage', owner: 'ext:b' }}));
             all(deliver({{ id: 1, ch: 'guess', result: 'x' }}));
             await settle();
             assert.deepEqual(top.run('document.said.join()').split(',').sort(),
               ['ext:a https://a.test/', 'ext:b https://a.test/', 'storage']);
             assert.deepEqual(frame.run('document.said.join()').split(',').sort(),
               ['ext:a https://ad.test/', 'ext:b https://ad.test/', 'storage']);",
            setup()
        ));
    }

    #[test]
    fn a_page_can_neither_replace_nor_use_nor_watch_it() {
        in_node(&format!(
            "{}
             const page = openPage('https://a.test/');
             for (const s of [hook, a]) page.run(s);
             // A page that knew the name.
             assert.throws(() => page.run(name + ' = null'), /constant/);
             assert.equal(page.run(name + '()'), undefined);
             assert.equal(page.run(name + '(\"guess\")'), undefined);
             assert.deepEqual(page.run('Reflect.ownKeys(' + name + ').join()'), 'length,name');
             assert.ok(!page.run('String(' + name + ')').includes({}));
             // One that replaced all a message could go through.
             page.run(`var seen = [];
               for (const p of [Map.prototype, Set.prototype, Array.prototype, Function.prototype])
                 for (const k of Object.getOwnPropertyNames(p)) {{
                   const f = Object.getOwnPropertyDescriptor(p, k).value;
                   if (typeof f === 'function' && k !== 'constructor' && !['push', 'join', 'includes', 'call', 'apply'].includes(k))
                     p[k] = function (...args) {{ seen.push(k, new Error().stack, ...args); return f.apply(this, args); }};
                 }}
               for (const k of ['event', 'ch', 'id', 'owner', 'answer', 'error'])
                 Object.defineProperty(Object.prototype, k, {{ get() {{ seen.push('get', this.result); }}, set(v) {{ seen.push('set', v); }} }});`);
             const [m] = page.sent;
             page.run(answer(m, 'secret'));
             page.run(deliver({{ event: 'message', owner: 'ext:a', payload: 'secret' }}));
             await settle();
             const seen = page.run('seen.map(String)').join('\\n');
             for (const s of ['secret', m.ch, m.t, name]) assert.ok(!seen.includes(s), s + ' in ' + seen);
             assert.equal(page.run('document.said[0].length'), 2);",
            setup(),
            Hook::new("tok").key
        ));
    }

    #[test]
    fn a_script_sets_it_up_where_it_is_missing() {
        in_node(&format!(
            "{}
             const page = openPage('https://a.test/');
             const before = page.names();
             // Nothing there yet: an answer goes nowhere, without an error.
             page.run(deliver({{ id: 1, ch: 'x', result: 1 }}));
             for (const s of [a, b]) page.run(s);
             assert.deepEqual(page.names().filter((n) => !before.includes(n)), [name]);
             const {{ writable, configurable, enumerable }} = page.run('Object.getOwnPropertyDescriptor(window, \"' + name + '\")');
             assert.deepEqual([writable, configurable, enumerable], [false, false, false]);
             for (const m of page.sent) page.run(answer(m, m.owner));
             await settle();
             assert.equal(page.run('document.said.join()'), 'ext:a,ext:b');",
            setup()
        ));
    }

    #[test]
    fn a_second_run_keeps_the_first_hook() {
        in_node(&format!(
            "{}
             const page = openPage('https://a.test/');
             for (const s of [hook, a]) page.run(s);
             assert.throws(() => page.run(hook), /already been declared/);
             page.run(a);
             const [first, second] = page.sent;
             assert.notEqual(first.ch, second.ch);
             page.run(answer(second, 2));
             page.run(answer(first, 1));
             await settle();
             assert.equal(page.run('document.said.join()'), '1,2');",
            setup()
        ));
    }
}
