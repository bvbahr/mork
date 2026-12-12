//! Purity, import-root, JSON-representability, Worker-isolation and console-channel rules
//! (DESIGN.md sections 1 and 3). Every failing case runs in one evaluator invocation so one Node
//! start covers the lot (AGENTS.md, Adding a test).

use std::io::{Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread::JoinHandle;
use std::time::Duration;

use mork_content::evaluate_given;
use mork_test_support::wall::HangGuard;

/// `(name, source, expected error substring)` for every denial and refusal that must fail.
const FAILING: &[(&str, &str, &str)] = &[
    // Clock denials
    ("date_call", "export default { 'f.json': Date() };", "Date() is denied"),
    ("date_new_empty", "export default { 'f.json': new Date().getTime() };", "new Date() without arguments is denied"),
    ("date_now", "export default { 'f.json': Date.now() };", "Date.now is denied"),
    // Randomness, crypto, performance, Intl
    ("math_random", "export default { 'f.json': Math.random() };", "Math.random is denied"),
    ("crypto_global", "export default { 'f.json': crypto.randomUUID() };", "crypto is denied"),
    ("performance_global", "export default { 'f.json': performance.now() };", "performance is denied"),
    ("intl_global", "export default { 'f.json': new Intl.NumberFormat().format(1) };", "Intl is denied"),
    // Locale methods
    ("number_locale", "export default { 'f.json': (123).toLocaleString() };", "toLocaleString is denied"),
    ("bigint_locale", "export default { 'f.json': (123n).toLocaleString() };", "toLocaleString is denied"),
    ("object_locale", "export default { 'f.json': ({ a: 1 }).toLocaleString() };", "toLocaleString is denied"),
    ("array_locale", "export default { 'f.json': [].toLocaleString() };", "toLocaleString is denied"),
    (
        "typed_array_locale",
        "export default { 'f.json': new Uint8Array().toLocaleString() };",
        "toLocaleString is denied",
    ),
    ("date_locale", "export default { 'f.json': new Date(0).toLocaleString() };", "toLocaleString is denied"),
    (
        "date_locale_date",
        "export default { 'f.json': new Date(0).toLocaleDateString() };",
        "toLocaleDateString is denied",
    ),
    (
        "date_locale_time",
        "export default { 'f.json': new Date(0).toLocaleTimeString() };",
        "toLocaleTimeString is denied",
    ),
    ("locale_compare", "export default { 'f.json': 'a'.localeCompare('b') };", "localeCompare is denied"),
    ("locale_lower", "export default { 'f.json': 'A'.toLocaleLowerCase() };", "toLocaleLowerCase is denied"),
    ("locale_upper", "export default { 'f.json': 'a'.toLocaleUpperCase() };", "toLocaleUpperCase is denied"),
    // Environment, network, GC-dependent globals
    ("process_global", "export default { 'f.json': process.version };", "process is denied"),
    ("fetch_global", "export default { 'f.json': typeof fetch };", "fetch is denied"),
    ("weakref_global", "export default { 'f.json': Boolean(new WeakRef({}).deref()) };", "WeakRef is denied"),
    (
        "finalization_registry",
        "export default { 'f.json': Boolean(new FinalizationRegistry(() => {})) };",
        "FinalizationRegistry is denied",
    ),
    // Code generation from strings (--disallow-code-generation-from-strings)
    ("eval_call", "export default { 'f.json': eval('1 + 1') };", "Code generation from strings disallowed"),
    (
        "function_ctor",
        "export default { 'f.json': new Function('return 1')() };",
        "Code generation from strings disallowed",
    ),
    // Import refusals
    (
        "import_builtin",
        "import fs from 'node:fs'; export default { 'f.json': !!fs };",
        "import refused (must be relative)",
    ),
    (
        "import_bare",
        "import ts from 'typescript'; export default { 'f.json': !!ts };",
        "import refused (must be relative)",
    ),
    (
        "import_ts_outside",
        "import * as x from '../../tools/content/impure/impure.ts'; export default { 'f.json': !!x };",
        "import refused (.ts outside content/)",
    ),
    (
        "import_json_outside",
        "import x from '../../tools/content/tsconfig.json' with { type: 'json' }; export default { 'f.json': x };",
        "import refused (.json outside content/ and assets/)",
    ),
    (
        "import_luau_outside",
        "import x from './not-ui.luau'; export default { 'f.json': x };",
        "import refused (.luau outside content/ui/)",
    ),
    (
        "import_disallowed_ext",
        "import * as x from '../../tools/content/evaluate.mjs'; export default { 'f.json': !!x };",
        "import refused (disallowed file type)",
    ),
    // Types that cannot be stripped fail the set that imports them, not the run
    ("ts_enum", "enum E { A } export default { 'f.json': E.A };", "TypeScript enum is not supported"),
    // JSON-unrepresentable values
    ("json_undefined", "export default { 'f.json': { a: undefined } };", "undefined is not representable"),
    ("json_array_hole", "const a = [1, , 3]; export default { 'f.json': a };", "array hole is not representable"),
    ("json_function", "export default { 'f.json': { f: () => 1 } };", "function is not representable"),
    ("json_symbol", "export default { 'f.json': { s: Symbol('x') } };", "symbol is not representable"),
    ("json_bigint", "export default { 'f.json': { b: 1n } };", "bigint is not representable"),
    ("json_nan", "export default { 'f.json': { n: Number.NaN } };", "non-finite number"),
    ("json_infinity", "export default { 'f.json': { n: Number.POSITIVE_INFINITY } };", "non-finite number"),
    ("json_neg_zero", "export default { 'f.json': { n: -0 } };", "-0 is not representable"),
    (
        "json_unsafe_int",
        "export default { 'f.json': { n: Number.MAX_SAFE_INTEGER + 1 } };",
        "exceeds Number.MAX_SAFE_INTEGER",
    ),
    ("json_large_float_int", "export default { 'f.json': { n: 1e16 } };", "exceeds Number.MAX_SAFE_INTEGER"),
    ("json_class_instance", "class Box { x = 1; } export default { 'f.json': new Box() };", "non-plain object"),
    ("json_map", "export default { 'f.json': new Map() };", "non-plain object"),
    ("json_date_instance", "export default { 'f.json': new Date(0) };", "non-plain object"),
    ("json_proto_override", "export default { 'f.json': { __proto__: { a: 1 } } };", "non-plain object"),
    (
        "json_changing_getter",
        "let n = 0; export default { 'f.json': { get x() { n += 1; return n === 1 ? 1 : Number.NaN; } } };",
        "accessor property is not representable in JSON at /f.json/x",
    ),
    (
        "json_non_enumerable",
        "const o: Record<string, unknown> = { a: 1 }; Object.defineProperty(o, 'hidden', { value: 2, enumerable: false }); export default { 'f.json': o };",
        "non-enumerable property is not representable in JSON at /f.json/hidden",
    ),
    (
        "json_array_extra_field",
        "const a: number[] = [1, 2]; (a as unknown as Record<string, unknown>).extra = 3; export default { 'f.json': a };",
        "extra array property (extra) is not representable in JSON at /f.json",
    ),
    (
        "json_lone_surrogate_value",
        "export default { 'f.json': { s: '\\uD800' } };",
        "ill-formed Unicode string is not representable in JSON at /f.json/s",
    ),
    (
        "json_lone_surrogate_key",
        "export default { 'f.json': { ['\\uD800']: 1 } };",
        "ill-formed Unicode key is not representable in JSON at /f.json/",
    ),
    (
        "pack_keyed_undefined",
        "import { keyed } from '../lib/pack.ts'; export default { 'f.json': keyed('p', { bad: undefined as unknown }) };",
        "undefined is not representable in JSON at /f.json/p:bad",
    ),
    ("json_default_fn", "export default () => ({ 'f.json': 1 });", "default export must not be a function"),
];

#[test]
fn purity_denials_import_refusals_and_json_refusals_all_hold_in_one_run() {
    // Also include sets that must succeed in the same batch:
    // - one that logs to console.log/console.error (stdout forwarded to stderr, result intact);
    // - one that mutates a library object and globalThis, followed by one that reads the library
    //   cleanly (proving per-Worker isolation);
    // - one whose document is a proxy that answers descriptors and reads differently (proving the
    //   output is the validated snapshot).
    let mut requests: Vec<(&str, &str)> = FAILING.iter().map(|(name, src, _)| (*name, *src)).collect();
    requests.push((
        "console_noise",
        "console.log('noise on stdout'); console.error('noise on stderr'); export default { 'f.json': { ok: true } };",
    ));
    requests.push((
        "mutator",
        "import common from './common.ts'; (common as Record<string, unknown>)['server.json'] = 'mutated'; (globalThis as Record<string, unknown>).__leaked = 1; export default { 'f.json': { ok: true } };",
    ));
    requests.push((
        "observer",
        "import common from './common.ts'; export default { 'f.json': { server_is_object: typeof common['server.json'] === 'object', leaked: '__leaked' in globalThis } };",
    ));
    // A proxy whose descriptors and whose reads disagree: the output must be what the walk read.
    requests.push((
        "snapshot_proxy",
        "const doc = new Proxy({ x: 0 }, { get: () => 99, getOwnPropertyDescriptor: () => ({ value: 1, enumerable: true, configurable: true, writable: true }) }); export default { 'f.json': doc };",
    ));

    let results = evaluate_given(&requests).expect("evaluator succeeds as a whole");
    assert_eq!(results.len(), requests.len());

    for (index, (name, _, expected)) in FAILING.iter().enumerate() {
        let err = results[index].as_ref().expect_err(&format!("case `{name}` was expected to fail with `{expected}`"));
        let prefix = format!("content/sets/{name}.content.ts (given): ");
        assert!(err.starts_with(&prefix), "case `{name}` error not attributed to its set: {err}");
        assert!(err.contains(expected), "case `{name}` failed with unexpected error: {err}");
        assert!(!err.contains("?given=1"), "case `{name}` leaked internal query URL: {err}");
    }

    let console_files = results[FAILING.len()].as_ref().expect("console_noise succeeds");
    let console_json: serde_json::Value = serde_json::from_str(&console_files["f.json"]).expect("JSON");
    assert_eq!(console_json, serde_json::json!({ "ok": true }));

    assert!(results[FAILING.len() + 1].is_ok(), "mutator succeeds in its own Worker");
    let observer_files = results[FAILING.len() + 2].as_ref().expect("observer succeeds");
    let observer_json: serde_json::Value = serde_json::from_str(&observer_files["f.json"]).expect("JSON");
    assert_eq!(observer_json, serde_json::json!({ "server_is_object": true, "leaked": false }));

    let proxy_files = results[FAILING.len() + 3].as_ref().expect("snapshot_proxy succeeds");
    let proxy_json: serde_json::Value = serde_json::from_str(&proxy_files["f.json"]).expect("JSON");
    assert_eq!(proxy_json, serde_json::json!({ "x": 1 }), "the output is the validated snapshot, not a second read");
}

#[test]
fn a_set_leaving_a_timer_running_does_not_keep_the_evaluator_alive() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let requests = serde_json::json!([{
        "kind": "given",
        "name": "lingering_interval",
        "source": "setInterval(() => {}, 60_000); export default { 'f.json': { ok: true } };",
    }]);
    // Owns the child from its spawn on: a panic in the setup or a hang kills and reaps it as the
    // panic unwinds.
    let mut evaluator = Reaped(
        Command::new("node")
            .arg("--disallow-code-generation-from-strings")
            .arg(root.join("tools/content/evaluate.mjs"))
            .arg(&root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("node starts"),
    );
    evaluator.0.stdin.take().expect("stdin").write_all(requests.to_string().as_bytes()).expect("the request is sent");
    let stdout = drained(evaluator.0.stdout.take().expect("stdout"));
    let stderr = drained(evaluator.0.stderr.take().expect("stderr"));
    let guard = HangGuard::start();
    let status = loop {
        if let Some(status) = evaluator.0.try_wait().expect("the evaluator's state is read") {
            break status;
        }
        guard.check("the evaluator's exit (Worker shutdown hung with a timer running)");
        std::thread::sleep(Duration::from_millis(20)); // wall: pace
    };
    let (stdout, stderr) = (stdout.join().expect("stdout drained"), stderr.join().expect("stderr drained"));
    assert!(status.success(), "{}", String::from_utf8_lossy(&stderr));
    let line: serde_json::Value = serde_json::from_slice(&stdout).expect("one JSON line");
    assert_eq!(line["ok"], true, "{line}");
}

/// Reads `pipe` to its end on a thread of its own, so a full pipe never stops the evaluator.
fn drained(mut pipe: impl Read + Send + 'static) -> JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        pipe.read_to_end(&mut bytes).ok();
        bytes
    })
}

/// A child that is killed and reaped when it goes out of scope still running.
struct Reaped(Child);

impl Drop for Reaped {
    fn drop(&mut self) {
        if self.0.try_wait().is_ok_and(|status| status.is_none()) {
            self.0.kill().expect("the hung evaluator is killed");
        }
        self.0.wait().expect("the evaluator is reaped");
    }
}
