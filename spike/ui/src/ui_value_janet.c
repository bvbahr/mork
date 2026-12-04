#include "ui_value.h"

void uv_bind_keys(void) {
#define UI_KEY_BIND(field, janet_name, luau_name) \
    ui_keys.field = janet_ckeywordv(janet_name);  \
    janet_gcroot(ui_keys.field);
    UI_KEYS(UI_KEY_BIND)
#undef UI_KEY_BIND
}

bool uv_tag_of(UiValue value, UiBytes *tag) {
    const Janet *items;
    int32_t count;
    if (!janet_indexed_view(value, &items, &count) || count == 0 || !janet_checktype(items[0], JANET_KEYWORD)) return false;
    tag->bytes = janet_unwrap_keyword(items[0]);
    tag->length = janet_string_length(tag->bytes);
    return true;
}

const char *uv_type_name(UiValue value) {
    return janet_type_names[janet_type(value)];
}

bool uv_node(UiValue value, Node *node, const char **why) {
    const Janet *items;
    int32_t count;
    if (!janet_indexed_view(value, &items, &count) || count == 0) {
        *why = "not a non-empty tuple";
        return false;
    }
    if (!uv_tag_of(value, &node->tag)) {
        *why = "tag is not a keyword";
        return false;
    }
    node->value = value;
    bool has_attrs = count > 1 && janet_checktypes(items[1], JANET_TFLAG_DICTIONARY);
    node->attrs = has_attrs ? items[1] : janet_wrap_nil();
    node->children = items + (has_attrs ? 2 : 1);
    node->child_count = count - (has_attrs ? 2 : 1);
    return true;
}

AttrRead uv_node_label(const Node *node, UiBytes *out) {
    if (node->child_count == 0) return ATTR_ABSENT;
    return node->child_count == 1 && uv_string(node->children[0], out) ? ATTR_OK : ATTR_WRONG;
}

int32_t uv_text_part_count(const Node *node) {
    return node->child_count;
}

AttrRead uv_text_part(const Node *node, int32_t index, UiBytes *out) {
    Janet part = node->children[index];
    if (uv_is_nil(part)) return ATTR_ABSENT;
    return uv_string(part, out) ? ATTR_OK : ATTR_WRONG;
}

bool uv_child_is_nil(const Node *node, int32_t index) {
    return uv_is_nil(node->children[index]);
}

UiValue uv_node_attr(UiValue node, UiKey key) {
    const Janet *items;
    int32_t count;
    if (!janet_indexed_view(node, &items, &count) || count < 2) return janet_wrap_nil();
    return uv_field(items[1], key);
}
