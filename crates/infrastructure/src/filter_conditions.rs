//! The conditions of uBlock Origin's lists (`!#if`, `!#else`, `!#endif`):
//! adblock-rust reads them as comments and would apply every branch at once.
//! Read as uBlock Origin 1.78.2 reads them (`utils.preparser` in its
//! `static-filtering-parser.js`), its oddities included: the lists are
//! written and tested against it.

/// What is true on Windows: WebView2 is Chromium.
const WINDOWS: &[&str] = &["ext_ublock", "env_chromium"];
/// On Android, whose web view is Chromium too.
const ANDROID: &[&str] = &["ext_ublock", "env_chromium", "env_mobile"];
/// On macOS and Linux: WebKit.
const WEBKIT: &[&str] = &["ext_ublock", "env_safari"];

/// What is true for the lists on this platform. Not `cap_html_filtering`,
/// `cap_ipaddress` nor `cap_user_stylesheet`: nothing here does what they
/// announce.
pub const HERE: &[&str] = if cfg!(target_os = "android") {
    ANDROID
} else if cfg!(windows) {
    WINDOWS
} else {
    WEBKIT
};

/// The names uBlock knows, false unless the platform says otherwise. Any
/// other makes its condition unknown, except the `cap_*` ones: a capability
/// uBlock does not know is one it does not have.
const KNOWN: [&str; 19] = [
    "ext_ublock",
    "ext_ubol",
    "ext_devbuild",
    "ext_abp",
    "env_brave",
    "env_chromium",
    "env_edge",
    "env_firefox",
    "env_legacy",
    "env_mobile",
    "env_mv3",
    "env_safari",
    "false",
    "adguard",
    "adguard_app_android",
    "adguard_app_cli",
    "adguard_app_ios",
    "adguard_app_mac",
    "adguard_app_windows",
];

/// AdGuard's names for its extensions, and what uBlock takes them for.
const ADGUARD_EXTENSIONS: [(&str, &str); 7] = [
    ("adguard_ext_android_cb", "false"),
    ("adguard_ext_chromium", "env_chromium"),
    ("adguard_ext_chromium_mv3", "env_mv3"),
    ("adguard_ext_edge", "env_edge"),
    ("adguard_ext_firefox", "env_firefox"),
    ("adguard_ext_opera", "env_chromium"),
    ("adguard_ext_safari", "false"),
];

/// Whether `token` (`env_mobile`, `!env_mobile`) holds where `env` is true;
/// `None` when unknown.
fn holds(token: &str, env: &[&str]) -> Option<bool> {
    let (negated, name) = match token.strip_prefix('!') {
        Some(name) => (true, name),
        None => (false, token),
    };
    let name = ADGUARD_EXTENSIONS
        .iter()
        .find(|(adguard, _)| *adguard == name)
        .map_or(name, |(_, same)| same);
    (KNOWN.contains(&name) || name.starts_with("cap_")).then(|| env.contains(&name) != negated)
}

/// Whether the condition `expr` holds where `env` is true; `None` when
/// unknown. As uBlock does: strictly from left to right (`&&` does not come
/// first), spaces around the operators, parentheses only around the whole.
fn evaluate(expr: &str, env: &[&str]) -> Option<bool> {
    let expr = expr
        .strip_prefix('(')
        .and_then(|e| e.strip_suffix(')'))
        .unwrap_or(expr);
    if expr.trim_start().starts_with(['&', '|']) {
        return None;
    }
    let mut words = expr.split_whitespace();
    let mut result = holds(words.next()?, env);
    while let Some(operator) = words.next() {
        let next = holds(words.next()?, env)?;
        result = match (operator, result) {
            ("||", Some(true)) => result,
            ("||", _) => Some(next),
            ("&&", Some(true)) => Some(next),
            ("&&", _) => result,
            _ => return None,
        };
    }
    result
}

/// The directive of `line`, and what follows it: `!#if env_mobile`.
fn directive(line: &str) -> Option<(&str, &str)> {
    let rest = line.strip_prefix("!#")?;
    let end = rest
        .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .unwrap_or(rest.len());
    Some(rest.split_at(end))
}

/// The conditions open where a list is being read, line by line.
pub struct Conditions<'a> {
    env: &'a [&'a str],
    /// One per `!#if` not closed yet, whether its branch applies; `None`
    /// when unknown: both branches do.
    open: Vec<Option<bool>>,
}

impl<'a> Conditions<'a> {
    pub fn new(env: &'a [&'a str]) -> Self {
        Self {
            env,
            open: Vec::new(),
        }
    }

    /// Reads the next line of the list; whether it applies.
    pub fn read(&mut self, line: &str) -> bool {
        match directive(line) {
            Some(("if", expr)) => self.open.push(evaluate(expr.trim(), self.env)),
            Some(("else", _)) => {
                if let Some(Some(applies)) = self.open.last_mut() {
                    *applies = !*applies;
                }
            }
            Some(("endif", _)) => {
                self.open.pop();
            }
            _ => {}
        }
        !self.open.contains(&Some(false))
    }
}

/// The lines of `list` that apply where `env` is true.
pub fn applying(list: &str, env: &[&str]) -> String {
    let mut conditions = Conditions::new(env);
    list.split_inclusive('\n')
        .filter(|line| conditions.read(line))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rules (`a`, `b`...) of `list` that apply under `env`.
    fn rules(list: &str, env: &[&str]) -> String {
        applying(list, env)
            .lines()
            .filter(|l| !l.starts_with('!'))
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn each_platform_has_its_names() {
        for (token, windows, android, webkit) in [
            ("ext_ublock", true, true, true),
            ("env_chromium", true, true, false),
            ("env_mobile", false, true, false),
            ("env_safari", false, false, true),
            ("env_firefox", false, false, false),
            ("env_mv3", false, false, false),
            ("ext_ubol", false, false, false),
            ("cap_html_filtering", false, false, false),
            ("cap_ipaddress", false, false, false),
            ("cap_user_stylesheet", false, false, false),
            ("cap_from_the_future", false, false, false),
            ("adguard", false, false, false),
            ("adguard_ext_chromium", true, true, false),
            ("adguard_ext_safari", false, false, false),
            ("ext_abp", false, false, false),
            ("false", false, false, false),
        ] {
            for (env, expected) in [(WINDOWS, windows), (ANDROID, android), (WEBKIT, webkit)] {
                assert_eq!(evaluate(token, env), Some(expected), "{token} {env:?}");
                let not = format!("!{token}");
                assert_eq!(evaluate(&not, env), Some(!expected), "{not} {env:?}");
            }
        }
        assert!([WINDOWS, ANDROID, WEBKIT].contains(&HERE));
    }

    #[test]
    fn conditions_combine_from_left_to_right() {
        for (expr, windows, android) in [
            ("env_chromium && env_mobile", false, true),
            ("env_chromium && !env_mobile", true, false),
            ("env_firefox || env_mobile", false, true),
            ("(env_chromium && !env_mobile)", true, false),
            ("( env_mobile )", false, true),
            // `||` first here: uBlock has no precedence.
            ("env_chromium || env_chromium && env_mobile", false, true),
            ("env_mobile && env_firefox || env_chromium", true, true),
        ] {
            assert_eq!(evaluate(expr, WINDOWS), Some(windows), "{expr}");
            assert_eq!(evaluate(expr, ANDROID), Some(android), "{expr}");
        }
    }

    #[test]
    fn what_ublock_cannot_read_is_unknown() {
        for expr in [
            "",
            "()",
            "env_unheard_of",
            "!env_unheard_of",
            "!!env_mobile",
            "! env_mobile",
            "env_chromium&&env_mobile",
            "env_chromium &&env_mobile",
            "env_chromium env_mobile",
            "env_chromium &&",
            "env_chromium & env_mobile",
            "&& env_chromium",
            "|| env_chromium",
            "env_chromium || env_unheard_of",
            "env_unheard_of && env_chromium",
            // Parentheses inside, or two pairs.
            "env_chromium && (env_mobile || env_firefox)",
            "(env_chromium) && (env_mobile)",
            "!(env_mobile)",
        ] {
            assert_eq!(evaluate(expr, WINDOWS), None, "{expr}");
        }
        // Only the first word may be unknown.
        assert_eq!(evaluate("unheard_of || env_chromium", WINDOWS), Some(true));
        assert_eq!(evaluate("unheard_of || env_mobile", WINDOWS), Some(false));
    }

    #[test]
    fn only_the_branch_that_holds_applies() {
        let list = "a\n!#if env_mobile\nb\n!#else\nc\n!#endif\nd\n";
        assert_eq!(rules(list, WINDOWS), "a c d");
        assert_eq!(rules(list, ANDROID), "a b d");
        let crlf = list.replace('\n', "\r\n");
        assert_eq!(rules(&crlf, WINDOWS), "a c d");
        assert_eq!(rules(&crlf, ANDROID), "a b d");
        // Nothing to leave out: the list as it is.
        assert_eq!(applying("a\n\nb", WINDOWS), "a\n\nb");
    }

    #[test]
    fn conditions_nest() {
        let list = "\
!#if env_chromium
a
!#if env_mobile
b
!#else
c
!#endif
d
!#else
e
!#if env_safari
f
!#else
g
!#endif
h
!#endif
i";
        assert_eq!(rules(list, WINDOWS), "a c d i");
        assert_eq!(rules(list, ANDROID), "a b d i");
        assert_eq!(rules(list, WEBKIT), "e f h i");
    }

    #[test]
    fn an_unknown_condition_leaves_out_nothing() {
        let list = "!#if unheard_of\na\n!#else\nb\n!#endif\nc";
        assert_eq!(rules(list, WINDOWS), "a b c");
        // Inside a branch that does not hold, neither applies.
        let list = format!("!#if false\n{list}\n!#endif\nd");
        assert_eq!(rules(&list, WINDOWS), "d");
    }

    #[test]
    fn unbalanced_directives_are_read_as_ublock_does() {
        // Alone, they do nothing.
        assert_eq!(rules("a\n!#else\nb\n!#endif\nc", WINDOWS), "a b c");
        // Never closed: until the end.
        assert_eq!(rules("a\n!#if false\nb\nc", WINDOWS), "a");
        // A second `!#else` turns back.
        let list = "!#if false\na\n!#else\nb\n!#else\nc\n!#endif\nd";
        assert_eq!(rules(list, WINDOWS), "b d");
    }

    #[test]
    fn only_whole_directives_count() {
        for comment in ["! #if false", " !#if false", "!#iffy false", "!# if false"] {
            assert_eq!(
                applying(&format!("{comment}\na"), WINDOWS),
                format!("{comment}\na")
            );
        }
        assert_eq!(rules("!#if(false)\na\n!#endif // b\nc", WINDOWS), "c");
    }
}
