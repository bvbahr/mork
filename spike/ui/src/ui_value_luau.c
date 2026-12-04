#include "ui_value.h"

thread_local lua_State *ui_L;

void uv_bind_keys(void) {
#define UI_KEY_BIND(field, janet_name, luau_name) \
    lua_pushstring(ui_L, luau_name);              \
    ui_keys.field = lua_ref(ui_L, -1);            \
    lua_pop(ui_L, 1);
    UI_KEYS(UI_KEY_BIND)
#undef UI_KEY_BIND
}

bool uv_tag_of(UiValue value, UiBytes *tag) {
    UiScope scope = uv_scope();
    bool found = uv_string(uv_field(value, ui_keys.tag), tag);
    uv_unscope(scope);
    return found;
}

const char *uv_type_name(UiValue value) {
    return lua_typename(ui_L, lua_type(ui_L, value));
}

bool uv_node(UiValue value, Node *node, const char **why) {
    if (!uv_is_map(value)) {
        *why = "not a table";
        return false;
    }
    if (!uv_tag_of(value, &node->tag)) {
        *why = "tag is not a string";
        return false;
    }
    node->value = value;
    node->attrs = value;
    node->children = 0;
    node->child_count = 0;
    UiValue children = uv_field(value, ui_keys.children);
    if (!uv_is_nil(children) && !uv_list(children, &node->children, &node->child_count)) {
        *why = "children is not a list";
        return false;
    }
    return true;
}

// A field that holds one string, or nothing.
static AttrRead string_field(const Node *node, UiKey key, UiBytes *out) {
    UiValue value = uv_field(node->value, key);
    if (uv_is_nil(value)) return ATTR_ABSENT;
    return uv_string(value, out) ? ATTR_OK : ATTR_WRONG;
}

AttrRead uv_node_label(const Node *node, UiBytes *out) {
    return string_field(node, ui_keys.label, out);
}

int32_t uv_text_part_count(const Node *node) {
    (void)node;
    return 1;
}

AttrRead uv_text_part(const Node *node, int32_t index, UiBytes *out) {
    (void)index;
    return string_field(node, ui_keys.text, out);
}

bool uv_child_is_nil(const Node *node, int32_t index) {
    UiScope scope = uv_scope();
    bool skipped = uv_is_skipped(uv_list_at(node->children, index));
    uv_unscope(scope);
    return skipped;
}

UiValue uv_node_attr(UiValue node, UiKey key) {
    return uv_field(node, key);
}
