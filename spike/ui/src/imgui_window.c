#include "imgui_window.h"

#include "cimgui.h"
#include "sokol_gfx.h"
#include "sokol_imgui.h"

// The keys ImGui's navigation and text editing use; the rest mean nothing to it here.
static ImGuiKey key_of(sapp_keycode key) {
    if (key >= SAPP_KEYCODE_A && key <= SAPP_KEYCODE_Z) return (ImGuiKey)(ImGuiKey_A + (key - SAPP_KEYCODE_A));
    if (key >= SAPP_KEYCODE_0 && key <= SAPP_KEYCODE_9) return (ImGuiKey)(ImGuiKey_0 + (key - SAPP_KEYCODE_0));
    switch (key) {
        case SAPP_KEYCODE_SPACE: return ImGuiKey_Space;
        case SAPP_KEYCODE_ESCAPE: return ImGuiKey_Escape;
        case SAPP_KEYCODE_ENTER: return ImGuiKey_Enter;
        case SAPP_KEYCODE_KP_ENTER: return ImGuiKey_KeypadEnter;
        case SAPP_KEYCODE_TAB: return ImGuiKey_Tab;
        case SAPP_KEYCODE_BACKSPACE: return ImGuiKey_Backspace;
        case SAPP_KEYCODE_INSERT: return ImGuiKey_Insert;
        case SAPP_KEYCODE_DELETE: return ImGuiKey_Delete;
        case SAPP_KEYCODE_RIGHT: return ImGuiKey_RightArrow;
        case SAPP_KEYCODE_LEFT: return ImGuiKey_LeftArrow;
        case SAPP_KEYCODE_DOWN: return ImGuiKey_DownArrow;
        case SAPP_KEYCODE_UP: return ImGuiKey_UpArrow;
        case SAPP_KEYCODE_PAGE_UP: return ImGuiKey_PageUp;
        case SAPP_KEYCODE_PAGE_DOWN: return ImGuiKey_PageDown;
        case SAPP_KEYCODE_HOME: return ImGuiKey_Home;
        case SAPP_KEYCODE_END: return ImGuiKey_End;
        case SAPP_KEYCODE_LEFT_SHIFT: return ImGuiKey_LeftShift;
        case SAPP_KEYCODE_RIGHT_SHIFT: return ImGuiKey_RightShift;
        case SAPP_KEYCODE_LEFT_CONTROL: return ImGuiKey_LeftCtrl;
        case SAPP_KEYCODE_RIGHT_CONTROL: return ImGuiKey_RightCtrl;
        case SAPP_KEYCODE_LEFT_ALT: return ImGuiKey_LeftAlt;
        case SAPP_KEYCODE_RIGHT_ALT: return ImGuiKey_RightAlt;
        case SAPP_KEYCODE_LEFT_SUPER: return ImGuiKey_LeftSuper;
        case SAPP_KEYCODE_RIGHT_SUPER: return ImGuiKey_RightSuper;
        default: return ImGuiKey_None;
    }
}

static void modifiers(uint32_t mods) {
    simgui_add_key_event(ImGuiMod_Ctrl, (mods & SAPP_MODIFIER_CTRL) != 0);
    simgui_add_key_event(ImGuiMod_Shift, (mods & SAPP_MODIFIER_SHIFT) != 0);
    simgui_add_key_event(ImGuiMod_Alt, (mods & SAPP_MODIFIER_ALT) != 0);
    simgui_add_key_event(ImGuiMod_Super, (mods & SAPP_MODIFIER_SUPER) != 0);
}

void imgui_window_event(const sapp_event *event) {
    const float scale = sapp_dpi_scale();
    switch (event->type) {
        case SAPP_EVENTTYPE_FOCUSED: simgui_add_focus_event(true); break;
        case SAPP_EVENTTYPE_UNFOCUSED: simgui_add_focus_event(false); break;
        case SAPP_EVENTTYPE_MOUSE_DOWN:
        case SAPP_EVENTTYPE_MOUSE_UP:
            modifiers(event->modifiers);
            simgui_add_mouse_pos_event(event->mouse_x / scale, event->mouse_y / scale);
            simgui_add_mouse_button_event((int)event->mouse_button, event->type == SAPP_EVENTTYPE_MOUSE_DOWN);
            break;
        case SAPP_EVENTTYPE_MOUSE_MOVE: simgui_add_mouse_pos_event(event->mouse_x / scale, event->mouse_y / scale); break;
        case SAPP_EVENTTYPE_MOUSE_SCROLL: simgui_add_mouse_wheel_event(event->scroll_x, event->scroll_y); break;
        case SAPP_EVENTTYPE_KEY_DOWN:
        case SAPP_EVENTTYPE_KEY_UP:
            modifiers(event->modifiers);
            simgui_add_key_event(key_of(event->key_code), event->type == SAPP_EVENTTYPE_KEY_DOWN);
            break;
        case SAPP_EVENTTYPE_CHAR:
            // Control characters, and characters typed with a modifier held, are shortcuts, not text.
            modifiers(event->modifiers);
            if (event->char_code >= 32 && event->char_code != 127 &&
                !(event->modifiers & (SAPP_MODIFIER_ALT | SAPP_MODIFIER_CTRL | SAPP_MODIFIER_SUPER))) {
                simgui_add_input_character(event->char_code);
            }
            break;
        default: break;
    }
}

void imgui_window_cursor(void) {
    sapp_mouse_cursor cursor;
    switch (igGetMouseCursor()) {
        case ImGuiMouseCursor_TextInput: cursor = SAPP_MOUSECURSOR_IBEAM; break;
        case ImGuiMouseCursor_ResizeAll: cursor = SAPP_MOUSECURSOR_RESIZE_ALL; break;
        case ImGuiMouseCursor_ResizeNS: cursor = SAPP_MOUSECURSOR_RESIZE_NS; break;
        case ImGuiMouseCursor_ResizeEW: cursor = SAPP_MOUSECURSOR_RESIZE_EW; break;
        case ImGuiMouseCursor_ResizeNESW: cursor = SAPP_MOUSECURSOR_RESIZE_NESW; break;
        case ImGuiMouseCursor_ResizeNWSE: cursor = SAPP_MOUSECURSOR_RESIZE_NWSE; break;
        case ImGuiMouseCursor_Hand: cursor = SAPP_MOUSECURSOR_POINTING_HAND; break;
        case ImGuiMouseCursor_NotAllowed: cursor = SAPP_MOUSECURSOR_NOT_ALLOWED; break;
        default: cursor = SAPP_MOUSECURSOR_ARROW; break;
    }
    sapp_set_mouse_cursor(cursor);
}
