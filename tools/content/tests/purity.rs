//! Purity, import-root, JSON-representability, Worker-isolation and console-channel rules
//! (DESIGN.md sections 1 and 3). Every failing case runs in one evaluator invocation so one Node
//! start covers the lot (AGENTS.md, Adding a test).

use std::io::{Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread::JoinHandle;
use std::time::Duration;

use mork_content::evaluate_given;
use mork_test_support::Scratch;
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

/// A module whose types cannot be stripped, or that cannot be read, fails each set that imports it,
/// naming it, and no other set, whether or not another module of content/ is unreadable. It needs a
/// repository of its own to hold such modules.
#[test]
fn a_library_that_cannot_be_loaded_fails_the_sets_importing_it_and_no_others() {
    let scratch = Scratch::new("content-purity-library");
    let root = scratch.path();
    let lib = root.join("content/lib");
    std::fs::create_dir_all(&lib).expect("the library folder is made");
    std::fs::write(lib.join("unstrippable.ts"), "export enum Colour { Red }\n").expect("the library is written");
    #[cfg(unix)]
    std::os::unix::fs::symlink(root.join("nowhere.ts"), lib.join("dangling.ts")).expect("the dangling link is made");

    let importing = "import { Colour } from '../lib/unstrippable.ts'; export default { 'f.json': Colour.Red };";
    let lines = evaluate_in(
        root,
        &[("first", importing), ("second", importing), ("third", "export default { 'f.json': { ok: true } };")],
    );
    assert_eq!(lines.len(), 3);
    for (index, name) in ["first", "second"].iter().enumerate() {
        assert_eq!(lines[index]["ok"], false, "{name} imports the library: {}", lines[index]);
        let error = lines[index]["error"].as_str().expect("an error");
        let prefix = format!("content/sets/{name}.content.ts (given): ");
        assert!(error.starts_with(&prefix), "{name}'s error is attributed to {name}: {error}");
        assert!(error.contains("content/lib/unstrippable.ts"), "{name}'s error names the library: {error}");
        assert!(error.contains("TypeScript enum is not supported"), "{name}'s error says why: {error}");
    }
    assert_eq!(lines[2]["ok"], true, "the set that does not import it is evaluated, though a link in content/ dangles");
}

/// One evaluator run over the repository at `root` (and optional `--private-root`): the result
/// line of each `(name, source)` given set, in order.
fn evaluate_in_with_private(root: &Path, private_root: Option<&Path>, sets: &[(&str, &str)]) -> Vec<serde_json::Value> {
    let requests: Vec<serde_json::Value> = sets
        .iter()
        .map(|(name, source)| serde_json::json!({ "kind": "given", "name": name, "source": source }))
        .collect();
    evaluate_requests(root, private_root, requests)
}

/// One evaluator run over the repository at `root` (and optional `--private-root`) for raw JSON
/// requests.
fn evaluate_requests(
    root: &Path,
    private_root: Option<&Path>,
    requests: Vec<serde_json::Value>,
) -> Vec<serde_json::Value> {
    let mut cmd = Command::new("node");
    cmd.arg("--disallow-code-generation-from-strings")
        .arg("--disable-warning=ExperimentalWarning")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("evaluate.mjs"))
        .arg(root);
    if let Some(private) = private_root {
        cmd.arg("--private-root").arg(private);
    }
    let output = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .and_then(|mut evaluator| {
            let stdin = evaluator.stdin.take().expect("stdin");
            let sent = std::thread::spawn(move || {
                let mut stdin = stdin;
                stdin.write_all(serde_json::Value::Array(requests).to_string().as_bytes())
            });
            let output = evaluator.wait_with_output();
            sent.join().expect("the request is sent").expect("the request is written");
            output
        })
        .expect("the evaluator runs");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8(output.stdout)
        .expect("UTF-8")
        .lines()
        .map(|line| serde_json::from_str(line).expect("JSON"))
        .collect()
}

/// One evaluator run over the repository at `root`: the result line of each `(name, source)` set,
/// in order.
fn evaluate_in(root: &Path, sets: &[(&str, &str)]) -> Vec<serde_json::Value> {
    evaluate_in_with_private(root, None, sets)
}

/// A UI script checked out with CRLF compiles to the bytes of the same script checked out with LF
/// (DESIGN.md section 5): the one source read verbatim into the output.
#[test]
fn a_ui_script_with_crlf_line_endings_compiles_to_the_bytes_of_one_with_lf() {
    let scratch = Scratch::new("content-purity-crlf");
    let root = scratch.path();
    let ui = root.join("content/ui");
    std::fs::create_dir_all(&ui).expect("the ui folder is made");
    std::fs::write(ui.join("lf.luau"), "local a = 1\nreturn a\n").expect("the LF script is written");
    std::fs::write(ui.join("crlf.luau"), "local a = 1\r\nreturn a\r\n").expect("the CRLF script is written");

    let source = "import lf from '../ui/lf.luau'; import crlf from '../ui/crlf.luau'; export default { 'ui.luau': crlf, 'lf.luau': lf };";
    let lines = evaluate_in(root, &[("crlf", source)]);
    assert_eq!(lines[0]["ok"], true, "{}", lines[0]);
    let files = &lines[0]["value"];
    assert_eq!(files["ui.luau"], "local a = 1\nreturn a\n", "{files}");
    assert_eq!(files["ui.luau"], files["lf.luau"], "{files}");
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

/// `(name, source, expected error substring or None for success)` under `--private-root alpha`.
const PRIVATE_CASES: &[(&str, &str, Option<&str>)] = &[
    (
        "valid_fallback",
        "import { change } from '../lib/overlay.ts'; \
         import body from '../packs/mork.body.ts'; \
         import common from './common.ts'; \
         import plain from '../packs/alpha.plain.ts'; \
         export default { 'ok.json': typeof change === 'function' && Boolean(body) && Boolean(common['server.json']) && plain.ok };",
        None,
    ),
    ("purity_date", "export default { 'f.json': Date.now() };", Some("Date.now is denied")),
    ("purity_process", "export default { 'f.json': process.version };", Some("process is denied")),
    (
        "purity_builtin",
        "import fs from 'node:fs'; export default { 'f.json': !!fs };",
        Some("import refused (must be relative)"),
    ),
    (
        "escape_sibling_game",
        "import b from '../../beta/packs/beta.pack.ts'; export default { 'f.json': b };",
        Some("import refused (escapes private root)"),
    ),
    (
        "non_content_notes_ok",
        "import { note } from '../notes/ok.ts'; export default { 'f.json': note };",
        Some("import refused (.ts in private root outside packs/, sets/, lib/)"),
    ),
    (
        "non_content_tools",
        "import t from '../tools/throwaway.ts'; export default { 'f.json': !!t };",
        Some("import refused (.ts in private root outside packs/, sets/, lib/)"),
    ),
    (
        "non_content_root_ts",
        "import { top } from '../scratch.ts'; export default { 'f.json': top };",
        Some("import refused (.ts in private root outside packs/, sets/, lib/)"),
    ),
    (
        "non_content_notes_luau",
        "import x from '../notes/extra.luau'; export default { 'f.json': x };",
        Some("import refused (.luau in private root outside ui/)"),
    ),
    (
        "shadow_public_pack",
        "import p from '../packs/mork.natural-world.ts'; export default { 'f.json': p };",
        Some("import refused (shadows public module content/packs/mork.natural-world.ts)"),
    ),
    (
        "shadow_public_lib",
        "import { keyed } from '../lib/pack.ts'; export default { 'f.json': keyed };",
        Some("import refused (shadows public module content/lib/pack.ts)"),
    ),
    (
        "shadow_public_set_import",
        "import b from './base.content.ts'; export default { 'f.json': b };",
        Some("import refused (shadows public module content/sets/base.content.ts)"),
    ),
    (
        "shadow_public_ui",
        "import u from '../ui/base.luau'; export default { 'f.json': u };",
        Some("import refused (shadows public module content/ui/base.luau)"),
    ),
];

/// Populates sibling `alpha` and `beta` game folders under `root` for private-root purity tests.
fn setup_private_games(root: &Path) -> std::path::PathBuf {
    let alpha = root.join("alpha");
    let beta = root.join("beta");
    for dir in [
        alpha.join("packs"),
        alpha.join("sets"),
        alpha.join("lib"),
        alpha.join("ui"),
        alpha.join("notes"),
        alpha.join("tools"),
        beta.join("packs"),
    ] {
        std::fs::create_dir_all(&dir).expect("create game subdir");
    }

    std::fs::write(
        alpha.join("lib/helper.ts"),
        "import { keyed } from '../lib/pack.ts';\nexport const tagged = (k: string) => keyed('alpha', { [k]: 1 });\n",
    )
    .expect("write alpha/lib/helper.ts");
    std::fs::write(
        alpha.join("packs/alpha.pack.ts"),
        "import { tagged } from '../lib/helper.ts';\nexport default tagged('stone');\n",
    )
    .expect("write alpha/packs/alpha.pack.ts");
    std::fs::write(alpha.join("packs/alpha.plain.ts"), "export default { ok: true };\n")
        .expect("write alpha/packs/alpha.plain.ts");
    std::fs::write(alpha.join("ui/custom.luau"), "return 'alpha-ui'\r\n").expect("write alpha/ui/custom.luau");
    // Entrypoint reusing a public set name (`base.content.ts`).
    std::fs::write(
        alpha.join("sets/base.content.ts"),
        "import pack from '../packs/alpha.pack.ts';\n\
         import ui from '../ui/custom.luau';\n\
         import baseUi from '../ui/base.luau';\n\
         export default { 'pack.json': pack, 'ui.luau': ui, 'has_base_ui.json': baseUi.length > 0 };\n",
    )
    .expect("write alpha/sets/base.content.ts");

    // Non-content files beside packs/sets/lib/ui: throw-away TS (including unstrippable enum) and
    // notes that must never be stripped or importable.
    std::fs::write(alpha.join("notes/ok.ts"), "export const note = 'secret-note';\n").expect("write notes/ok.ts");
    std::fs::write(alpha.join("notes/broken.ts"), "export enum Unstrippable { A }\n").expect("write notes/broken.ts");
    std::fs::write(alpha.join("tools/throwaway.ts"), "import fs from 'node:fs'; export default fs;\n")
        .expect("write tools/throwaway.ts");
    std::fs::write(alpha.join("scratch.ts"), "export const top = 1;\n").expect("write scratch.ts");
    std::fs::write(alpha.join("notes/extra.luau"), "return 'no'\n").expect("write notes/extra.luau");
    std::fs::write(beta.join("packs/beta.pack.ts"), "export default { beta: true };\n").expect("write beta pack");

    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(beta.join("packs/beta.pack.ts"), alpha.join("packs/link-beta.ts"))
            .expect("symlink to sibling game");
        std::os::unix::fs::symlink(alpha.join("notes/ok.ts"), alpha.join("packs/link-notes.ts"))
            .expect("symlink to notes");
        std::os::unix::fs::symlink(beta.join("packs/missing.ts"), alpha.join("packs/link-dangling-escape.ts"))
            .expect("dangling symlink outside game dir");
    }
    alpha
}

/// Private content roots resolve private `{packs,sets,lib,ui}` and fall back to public `content/`
/// while keeping purity denials, refusing cross-game escapes and symlinks, refusing imports of
/// non-content files inside the game folder (which also stay unstripped), and refusing imported
/// shadowing while letting entrypoints reuse public set names.
#[test]
fn private_root_imports_purity_isolation_shadowing_and_non_content_refusal() {
    let scratch = Scratch::new("content-purity-private");
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let alpha = setup_private_games(scratch.path());

    // 1. Entrypoint reusing public name `base.content.ts` succeeds, importing private + public
    //    modules and ignoring unstrippable TS in `notes/` and `tools/`.
    let entry_lines = evaluate_requests(
        &repo,
        Some(&alpha),
        vec![serde_json::json!({ "kind": "file", "path": "sets/base.content.ts" })],
    );
    assert_eq!(entry_lines.len(), 1);
    assert_eq!(entry_lines[0]["ok"], true, "private base entrypoint succeeds: {}", entry_lines[0]);
    assert_eq!(entry_lines[0]["value"]["pack.json"], serde_json::json!({ "alpha:stone": 1 }));
    assert_eq!(entry_lines[0]["value"]["ui.luau"], "return 'alpha-ui'\n");
    assert_eq!(entry_lines[0]["value"]["has_base_ui.json"], true);

    // Shadowing modules added for step 2 (must be refused when imported).
    std::fs::write(alpha.join("packs/mork.natural-world.ts"), "export default {};\n").expect("write shadowing pack");
    std::fs::write(alpha.join("lib/pack.ts"), "export const keyed = () => ({});\n").expect("write shadowing lib");
    std::fs::write(alpha.join("ui/base.luau"), "return 'shadow'\n").expect("write shadowing ui");

    let mut cases: Vec<(&str, &str, Option<&str>)> = PRIVATE_CASES.to_vec();
    #[cfg(unix)]
    {
        cases.push((
            "symlink_sibling_game",
            "import b from '../packs/link-beta.ts'; export default { 'f.json': b };",
            Some("import refused (escapes private root)"),
        ));
        cases.push((
            "symlink_notes",
            "import { note } from '../packs/link-notes.ts'; export default { 'f.json': note };",
            Some("import refused (.ts in private root outside packs/, sets/, lib/)"),
        ));
        cases.push((
            "symlink_dangling_escape",
            "import b from '../packs/link-dangling-escape.ts'; export default { 'f.json': b };",
            Some("import refused (escapes private root)"),
        ));
    }

    let sets: Vec<(&str, &str)> = cases.iter().map(|(n, s, _)| (*n, *s)).collect();
    let lines = evaluate_in_with_private(&repo, Some(&alpha), &sets);
    assert_eq!(lines.len(), cases.len());
    for (index, (name, _, expected_err)) in cases.iter().enumerate() {
        match expected_err {
            None => assert_eq!(lines[index]["ok"], true, "case `{name}` failed: {}", lines[index]),
            Some(substr) => {
                assert_eq!(lines[index]["ok"], false, "case `{name}` unexpectedly passed: {}", lines[index]);
                let err = lines[index]["error"].as_str().expect("error string");
                assert!(err.contains(substr), "case `{name}` expected `{substr}`, got: {err}");
            }
        }
    }
}
