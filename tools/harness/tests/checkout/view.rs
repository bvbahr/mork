//! The script may never read a field. Compare all the fields the client puts on each table,
//! including whether it sets them unconditionally, with the type a mod sees.

use std::collections::BTreeMap;

const SCRIPT: &str = include_str!("../../../../client/src/ui_script.c");
const TYPES: &str = include_str!("../../../../content/ui/types.luau");

fn declared(table: &str) -> BTreeMap<&'static str, String> {
    let (_, body) = TYPES.split_once(&format!("export type {table} = {{")).expect("table type");
    let (body, _) = body.split_once("\n}").expect("end of type");
    let mut fields = BTreeMap::new();
    for line in body.lines().map(str::trim).filter(|s| !s.is_empty() && !s.starts_with("--")) {
        let (key, ty) = line.strip_suffix(',').expect("field").split_once(':').expect("typed field");
        assert!(fields.insert(key.trim(), ty.trim().to_owned()).is_none(), "duplicate {table}.{key}");
    }
    fields
}

// Name tables publish the unions checked by test_types. For direct strings the source
// decides whether a script may display the value; a tool id is only a control key.
fn string_type(value: &str) -> &'static str {
    let source = value.strip_suffix(");").expect("string setter");
    match source.split('[').next().expect("string source") {
        "UI_STAGE_NAMES" => "Stage",
        "UI_DECLINE_NAMES" => "Decline",
        "UI_START_FAILURE_NAMES" => "StartFailure",
        "UI_DENIAL_NAMES" => "Denial",
        "UI_VIEW_CAUSE_NAMES" => "ViewCause",
        "UI_SETTINGS_TROUBLE_NAMES" => "SettingsCause",
        "tool->id" => "string",
        "tool->words"
        | "tool->key"
        | "view->address"
        | "view->reason"
        | "view->key"
        | "view->pinned"
        | "view->known_servers"
        | "view->start_reason"
        | "view->player_folder"
        | "view->settings_why" => "Text",
        _ => panic!("unknown source {value}"),
    }
}

fn check_table(table: &str, body: &str) {
    assert_eq!(pushed_fields(table, body), declared(table), "fields of {table}");
}

fn pushed_fields<'a>(table: &str, body: &'a str) -> BTreeMap<&'a str, String> {
    let mut fields = BTreeMap::new();
    let mut depth = 0_usize;
    let mut pushed = None;
    for line in body.lines().map(str::trim).filter(|s| !s.is_empty()) {
        let ty = match line.split_once('(').map(|(call, _)| call) {
            Some("set_string") => string_type(line.split_once("\", ").expect("string value").1),
            Some("set_boolean") => "boolean",
            Some("lua_setfield") => pushed.take().expect("field value on stack"),
            Some("lua_setreadonly") => continue,
            Some("lua_createtable") if line == "lua_createtable(L, (int)devtools->tool_count, 0);" => {
                assert!(pushed.replace("{Tool}").is_none());
                continue;
            }
            Some("lua_pushnumber") => {
                assert!(pushed.replace("number").is_none());
                continue;
            }
            Some("push_devtools") => {
                assert!(pushed.replace("Devtools").is_none());
                continue;
            }
            Some("push_view_notice") => {
                assert!(pushed.replace("ViewNotice").is_none());
                continue;
            }
            Some("push_view_settings") => {
                assert!(pushed.replace("ViewSettings").is_none());
                continue;
            }
            Some("push_settings_notice") => {
                assert!(pushed.replace("SettingsNotice").is_none());
                continue;
            }
            // A list of offers, which sets its field itself.
            Some("set_offers") => {
                let key = line.split('"').nth(1).expect("literal key");
                let ty = match line.split(", ").nth(2).expect("list of offers") {
                    "pane->distances" => "{DistanceOffer}",
                    "pane->coarse" => "{CoarseOffer}",
                    "pane->fog" => "{FogOffer}",
                    other => panic!("unknown offers {other}"),
                };
                assert!(fields.insert(key, ty.to_owned()).is_none(), "duplicate {table}.{key}");
                continue;
            }
            Some("if ") if line.ends_with('{') => {
                depth += 1;
                continue;
            }
            None if line == "}" => {
                depth -= 1;
                continue;
            }
            _ => panic!("unexpected {table} statement {line}"),
        };
        let key = line.split('"').nth(1).expect("literal key");
        let optional = if depth == 0 { "" } else { "?" };
        assert!(fields.insert(key, format!("{ty}{optional}")).is_none(), "duplicate {table}.{key}");
    }
    assert_eq!(pushed, None, "unused value in {table}");
    assert_eq!(depth, 0, "unclosed condition in {table}");
    fields
}

// One helper fills the offers of all three lists: each list's array of names says which metres it gives, and the
// distances alone say why. So each offer's type is checked against the loop's body as that list runs it.
fn check_offers() {
    let (_, helper) = SCRIPT.split_once("static void set_offers(").expect("offers");
    let (helper, _) = helper.split_once("\n}").expect("end of offers");
    let offer = after_table(helper);
    let (offer, _) = offer.split_once("lua_rawseti(L, -2, (int)i + 1);").expect("end of each offer");
    let metres = "for (int value = 0; value < 2 && names[value] != nullptr; value++) {\n            \
                  lua_pushnumber(L, (double)offer->metres[value]);\n            \
                  lua_setfield(L, -2, names[value]);\n        }";
    let (before, rest) = offer.split_once(metres).expect("the metres of an offer");
    assert!(before.trim().is_empty(), "statements before the metres: {before}");
    let (always, why) = rest.split_once("if (says_why) {").expect("why an offer cannot be had");
    let (why, readonly) = why.split_once("\n        }").expect("end of why");
    let (_, call) = SCRIPT.split_once("static void push_view_settings(").expect("pane");
    for (table, list, says_why) in
        [("DistanceOffer", "DISTANCE", true), ("CoarseOffer", "COARSE", false), ("FogOffer", "FOG", false)]
    {
        let calls = format!(", {list}, {says_why});");
        assert_eq!(call.matches(&calls).count(), 1, "the offers of {table}");
        let (_, names) = call.split_once(&format!("{list}[2] = {{ ")).expect("names");
        let (names, _) = names.split_once(" };").expect("end of names");
        let body = format!("{always}{}{readonly}", if says_why { why } else { "" });
        let mut fields = pushed_fields(table, &body);
        for name in names.split(", ").filter(|&name| name != "nullptr") {
            assert!(fields.insert(name.trim_matches('"'), "number".to_owned()).is_none());
        }
        assert_eq!(fields, declared(table), "fields of {table}");
    }
}

// The hash capacity is a hint, not part of the type.
fn after_table(body: &str) -> &str {
    let (_, capacity) = body.split_once("lua_createtable(L, 0, ").expect("table");
    capacity.split_once(");").expect("end of table creation").1
}

#[test]
fn the_view_model_declares_the_fields_and_types_pushed_by_the_client() {
    for (helper, push) in [("set_string", "lua_pushstring"), ("set_boolean", "lua_pushboolean")] {
        let (_, body) = SCRIPT.split_once(&format!("static void {helper}(")).expect("setter");
        let (body, _) = body.split_once("\n}").expect("end of setter");
        assert!(body.contains(&format!("{push}(L, value);\n    lua_setfield(L, -2, field);")));
    }
    let (_, panel) = SCRIPT.split_once("static void push_devtools(").expect("panel");
    let (panel, notice) = panel.split_once("static void push_view_notice(").expect("notice");
    let (notice, view) = notice.split_once("static void push_view(").expect("view");
    let (notice, _) = notice.split_once("\n}").expect("end of notice");
    check_table("ViewNotice", after_table(notice));
    // Only the loop fills a different table. Keep both sides of it in the outer stack walk.
    let (before, array) = after_table(panel).split_once("for (").expect("tools loop");
    let tool = after_table(array);
    let (tool, tools) = tool.split_once("lua_rawseti(L, -2, (int)i + 1);").expect("array of tools");
    let (_, after) = tools.split_once('}').expect("end of loop");
    let (after, _) = after.split_once("\n}").expect("end of panel");
    let view = after_table(view);
    check_table("Tool", tool);
    check_table("Devtools", &format!("{before}{after}"));
    check_table("ViewModel", view.split_once("int fresh = lua_ref(").expect("end of view").0);
    check_offers();
    for (helper, table) in [("push_view_settings", "ViewSettings"), ("push_settings_notice", "SettingsNotice")] {
        let (_, body) = SCRIPT.split_once(&format!("static void {helper}(")).expect("helper");
        let (body, _) = body.split_once("\n}").expect("end of helper");
        check_table(table, after_table(body));
    }
}
