#include "ui_render.h"

#include <float.h>
#include <stdio.h>

#include "cimgui.h"
/* For the context's Ctrl+Tab keys, which only it holds. */
#include "cimgui_internal.h"
#include "ui_font.h"

void ui_render_allocate_from(UiPool *pool)
{
    igSetAllocatorFunctions(ui_pool_imgui_alloc, ui_pool_imgui_free, pool);
}

/* The glyphs the client draws, as inclusive ranges in ascending order: printable Latin-1, the
   ellipsis Dear ImGui cuts text with, and the replacement character it draws for any other. */
static const ImWchar UI_GLYPHS[][2] = {
    { 0x0020, 0x007E },
    { 0x00A0, 0x00FF },
    { 0x2026, 0x2026 },
    { 0xFFFD, 0xFFFD },
};
constexpr int UI_GLYPH_RANGES = sizeof UI_GLYPHS / sizeof UI_GLYPHS[0];

/* Every codepoint outside UI_GLYPHS, for ImFontConfig's GlyphExcludeRanges: from 1, as 0 ends the
   list, to the last a 16-bit ImWchar holds. */
static void exclude_the_rest(ImWchar excluded[static 2 * (UI_GLYPH_RANGES + 1) + 1])
{
    int n = 0;
    unsigned from = 1;
    for (int i = 0; i < UI_GLYPH_RANGES; i++) {
        if (UI_GLYPHS[i][0] > from) {
            excluded[n++] = (ImWchar)from;
            excluded[n++] = (ImWchar)(UI_GLYPHS[i][0] - 1);
        }
        from = UI_GLYPHS[i][1] + 1u;
    }
    if (from <= IM_UNICODE_CODEPOINT_MAX) {
        excluded[n++] = (ImWchar)from;
        excluded[n++] = (ImWchar)IM_UNICODE_CODEPOINT_MAX;
    }
    excluded[n] = 0;
}

static ImVec4 style_colour(const float colour[4])
{
    return (ImVec4){ colour[0], colour[1], colour[2], colour[3] };
}

/* The look's alone: the backing's colour is each line of the window's own text's too, at its own
   opacity (screen_text.h). */
void ui_render_style(const MorkUiLook *look)
{
    ImGuiStyle *style = igGetStyle();
    ImVec4 *colours = style->Colors;
    const MorkWindowColours *parts = &look->window_colours;
    colours[ImGuiCol_WindowBg] = style_colour(look->window_backing);
    colours[ImGuiCol_Text] = style_colour(parts->text);
    colours[ImGuiCol_Border] = style_colour(parts->border);
    colours[ImGuiCol_Separator] = style_colour(parts->separator);
    colours[ImGuiCol_TitleBg] = style_colour(parts->title_bar);
    colours[ImGuiCol_TitleBgActive] = style_colour(parts->title_bar_focused);
    colours[ImGuiCol_Button] = style_colour(parts->button);
    colours[ImGuiCol_ButtonHovered] = style_colour(parts->button_hovered);
    colours[ImGuiCol_ButtonActive] = style_colour(parts->button_pressed);
    colours[ImGuiCol_ResizeGrip] = style_colour(parts->resize_grip);
    colours[ImGuiCol_ResizeGripHovered] = style_colour(parts->resize_grip_hovered);
    colours[ImGuiCol_ResizeGripActive] = style_colour(parts->resize_grip_pressed);
    /* Dear ImGui draws a window's edge in its separator's hovered and held colours while the edge
       resizes it; a separator node is never dragged, so these are the edge's alone. */
    colours[ImGuiCol_SeparatorHovered] = style_colour(parts->resize_edge_hovered);
    colours[ImGuiCol_SeparatorActive] = style_colour(parts->resize_edge_pressed);
    colours[ImGuiCol_ScrollbarBg] = style_colour(parts->scrollbar);
    colours[ImGuiCol_ScrollbarGrab] = style_colour(parts->scrollbar_grab);
    colours[ImGuiCol_ScrollbarGrabHovered] = style_colour(parts->scrollbar_grab_hovered);
    colours[ImGuiCol_ScrollbarGrabActive] = style_colour(parts->scrollbar_grab_pressed);
    /* A frame is Dear ImGui's box behind a checkbox, which a toggle node is, and the client draws
       no other framed widget. */
    colours[ImGuiCol_FrameBg] = style_colour(parts->toggle);
    colours[ImGuiCol_FrameBgHovered] = style_colour(parts->toggle_hovered);
    colours[ImGuiCol_FrameBgActive] = style_colour(parts->toggle_pressed);
    colours[ImGuiCol_CheckMark] = style_colour(parts->toggle_mark);
    colours[ImGuiCol_NavCursor] = style_colour(parts->keyboard_cursor);
    style->DisabledAlpha = look->disabled_opacity;
}

bool ui_render_configure(const MorkUiLook *look)
{
    ImGuiIO *io = igGetIO();
    io->IniFilename = nullptr;
    io->LogFilename = nullptr;
    /* Arrows and Tab move between a window's controls, and Space or Enter presses one. Ctrl+Tab's
       list of windows is Dear ImGui's own window, which no script draws and the look does not
       style, so it is off. */
    io->ConfigFlags |= ImGuiConfigFlags_NavEnableKeyboard;
    ImGuiContext *context = igGetCurrentContext();
    context->ConfigNavWindowingKeyNext = 0;
    context->ConfigNavWindowingKeyPrev = 0;
    /* Dear ImGui copies the list when the font is added. */
    ImWchar excluded[2 * (UI_GLYPH_RANGES + 1) + 1];
    exclude_the_rest(excluded);
    /* ImFontConfig's defaults, which its C++ constructor sets. The font is read in place, never
       copied into the draw heap nor freed, as it lives in the binary: Dear ImGui takes it through a
       pointer it does not write through. Its size is the text's for every frame, and it holds
       UI_GLYPHS alone. */
    ImFontConfig config = {
        .FontDataOwnedByAtlas = false,
        .GlyphExcludeRanges = excluded,
        .GlyphMaxAdvanceX = FLT_MAX,
        .RasterizerMultiply = 1.0f,
        .RasterizerDensity = 1.0f,
        .ExtraSizeScale = 1.0f,
    };
    ImFont *font = ImFontAtlas_AddFontFromMemoryTTF(io->Fonts, (void *)ui_font_ttf, (int)ui_font_ttf_bytes,
                                                    look->text, &config, nullptr);
    if (font == nullptr) {
        fprintf(stderr, "ui: the client's font does not load\n");
        return false;
    }
    io->FontDefault = font;
    ui_render_style(look);
    /* Every glyph is baked now, at the one size and density the text is drawn at (the window is not
       high-DPI, so its density is 1), so the atlas is whole before the first frame and never grows
       in play, whatever a script writes: a codepoint outside the set marks the glyph index, which
       stops at U+FFFF, and draws U+FFFD. */
    ImFontBaked *baked = ImFont_GetFontBakedEx(font, look->text, config.RasterizerDensity);
    for (int i = 0; i < UI_GLYPH_RANGES; i++) {
        for (unsigned c = UI_GLYPHS[i][0]; c <= UI_GLYPHS[i][1]; c++) {
            ImFontBaked_FindGlyph(baked, (ImWchar)c);
        }
    }
    return true;
}

typedef struct Pass {
    const UiDrawList *list;
    const MorkUiLook *look;
    bool disabled;
    UiRendered rendered;
} Pass;

static const char *cmd_text(const Pass *pass, const UiDrawCmd *cmd)
{
    return pass->list->text + cmd->text;
}

static void place_window(const Pass *pass, const UiWindowPlacement *placement, unsigned slot)
{
    if (placement->flags & UI_WINDOW_PLACED) {
        const ImGuiViewport *viewport = igGetMainViewport();
        ImVec2 at = {
            viewport->WorkPos.x + placement->anchor[0] * viewport->WorkSize.x + placement->offset[0],
            viewport->WorkPos.y + placement->anchor[1] * viewport->WorkSize.y + placement->offset[1],
        };
        igSetNextWindowPosEx(at, ImGuiCond_Always, (ImVec2){ placement->anchor[0], placement->anchor[1] });
    } else {
        /* Unplaced windows cascade by slot, so that none hides another. */
        float at = pass->look->first_window + pass->look->window_cascade * (float)slot;
        igSetNextWindowPosEx((ImVec2){ at, at }, ImGuiCond_FirstUseEver, (ImVec2){});
    }
    if (placement->flags & UI_WINDOW_SIZED) {
        /* A side of 0 is fitted to the contents, every frame. */
        igSetNextWindowSize((ImVec2){ placement->size[0], placement->size[1] }, ImGuiCond_Always);
    }
}

/* False when the window is not shown and its contents are skipped. */
static bool begin_window(Pass *pass, const UiDrawCmd *cmd)
{
    /* "###" keys the window by its slot alone, so its title may change freely. */
    char name[UI_LIST_MAX_TITLE + 16];
    snprintf(name, sizeof name, "%.*s###w%u", (int)cmd->length, cmd_text(pass, cmd), (unsigned)cmd->slot);
    const UiWindowPlacement *placement = &pass->list->windows[cmd->slot];
    ImGuiWindowFlags flags = ImGuiWindowFlags_NoCollapse | ImGuiWindowFlags_NoSavedSettings;
    if (!(placement->flags & UI_WINDOW_SIZED)) {
        flags |= ImGuiWindowFlags_AlwaysAutoResize;
    }
    place_window(pass, placement, cmd->slot);
    if (!igBegin(name, nullptr, flags)) {
        igEnd();
        return false;
    }
    igBeginDisabled(pass->disabled);
    return true;
}

static void end_window(void)
{
    igEndDisabled();
    igEnd();
}

static void draw_error_text(const MorkUiLook *look, const char *text, const char *end)
{
    const float *colour = look->error_colour;
    igPushStyleColorImVec4(ImGuiCol_Text, (ImVec4){ colour[0], colour[1], colour[2], 1.0f });
    igTextUnformattedEx(text, end);
    igPopStyleColor();
}

static void draw_text(const Pass *pass, const UiDrawCmd *cmd)
{
    const char *text = cmd_text(pass, cmd);
    bool wrapped = cmd->flags & UI_DRAW_WRAP;
    if (wrapped) {
        igPushTextWrapPos(igGetCursorPosX() + cmd->w);
    }
    igTextUnformattedEx(text, text + cmd->length);
    if (wrapped) {
        igPopTextWrapPos();
    }
}

static void draw_button(Pass *pass, const UiDrawCmd *cmd)
{
    /* The node's id seeds Dear ImGui's, and "###" drops the label from it, so a label can change
       without losing a press. A 64-bit build keeps the whole id in the pointer. */
    char label[UI_LIST_MAX_LABEL + 8];
    snprintf(label, sizeof label, "%.*s###b", (int)cmd->length, cmd_text(pass, cmd));
    bool disabled = pass->disabled || (cmd->flags & UI_DRAW_DISABLED);
    igPushIDPtr((const void *)(uintptr_t)cmd->id);
    igBeginDisabled(disabled);
    bool clicked = igButton(label);
    igEndDisabled();
    igPopID();
    if (!disabled) {
        UiRendered *rendered = &pass->rendered;
        rendered->interactive = true;
        if (cmd->intent != UI_INTENT_TOOL) {
            rendered->other_interactive = true;
        }
        if (clicked) {
            rendered->asked = (UiAsk){ .intent = cmd->intent, .tool = cmd->tool };
        }
        /* A window is laid out unseen on the frame it appears, where nothing can be pressed and
           its buttons are not yet where they will be. */
        if (igIsWindowAppearing() || cmd->intent == UI_INTENT_TOOL) {
            return;
        }
        ImVec2 min = igGetItemRectMin();
        ImVec2 max = igGetItemRectMax();
        rendered->pressable[cmd->intent] = true;
        rendered->at[cmd->intent][0] = (min.x + max.x) * 0.5f;
        rendered->at[cmd->intent][1] = (min.y + max.y) * 0.5f;
    }
}

/* A toggle shows whether it is on as the script says, not as the press changes it: the press asks
   for its intent, and the client's answer comes back as the script's next tree. */
static void draw_toggle(Pass *pass, const UiDrawCmd *cmd)
{
    char label[UI_LIST_MAX_LABEL + 8];
    snprintf(label, sizeof label, "%.*s###t", (int)cmd->length, cmd_text(pass, cmd));
    bool disabled = pass->disabled || (cmd->flags & UI_DRAW_DISABLED);
    bool on = cmd->flags & UI_DRAW_ON;
    igPushIDPtr((const void *)(uintptr_t)cmd->id);
    igBeginDisabled(disabled);
    bool pressed = igCheckbox(label, &on);
    igEndDisabled();
    igPopID();
    if (!disabled) {
        pass->rendered.interactive = true;
        if (cmd->intent != UI_INTENT_TOOL) {
            pass->rendered.other_interactive = true;
        }
        if (pressed) {
            pass->rendered.asked = (UiAsk){ .intent = cmd->intent, .tool = cmd->tool };
        }
    }
}

/* The script's error, where the player sees it whatever the script drew. */
static void draw_error(const MorkUiLook *look, const char *error)
{
    const ImGuiViewport *viewport = igGetMainViewport();
    ImVec2 at = {
        viewport->WorkPos.x + look->error_margin,
        viewport->WorkPos.y + viewport->WorkSize.y - look->error_margin,
    };
    igSetNextWindowPosEx(at, ImGuiCond_Always, (ImVec2){ 0.0f, 1.0f });
    ImGuiWindowFlags flags = ImGuiWindowFlags_NoDecoration | ImGuiWindowFlags_NoInputs
                           | ImGuiWindowFlags_AlwaysAutoResize | ImGuiWindowFlags_NoSavedSettings
                           | ImGuiWindowFlags_NoFocusOnAppearing | ImGuiWindowFlags_NoNav;
    if (igBegin("###ui-error", nullptr, flags)) {
        igPushTextWrapPos(look->error_wrap);
        draw_error_text(look, error, nullptr);
        igPopTextWrapPos();
    }
    igEnd();
}

UiRendered ui_render(const UiHostView *view, const MorkUiLook *look)
{
    Pass pass = { .list = view->list, .look = look, .disabled = view->disabled };
    for (uint32_t i = 0; i < pass.list->cmd_count; i++) {
        const UiDrawCmd *cmd = &pass.list->cmds[i];
        switch (cmd->op) {
        case UI_DRAW_WINDOW:
            pass.rendered.windowed = true;
            if (!begin_window(&pass, cmd)) {
                /* Past the window's end, which the loop then steps beyond. */
                i = cmd->end;
            }
            break;
        case UI_DRAW_WINDOW_END:
            end_window();
            break;
        case UI_DRAW_TEXT:
            draw_text(&pass, cmd);
            break;
        case UI_DRAW_BUTTON:
            draw_button(&pass, cmd);
            break;
        case UI_DRAW_TOGGLE:
            draw_toggle(&pass, cmd);
            break;
        case UI_DRAW_BAD:
            draw_error_text(look, cmd_text(&pass, cmd), cmd_text(&pass, cmd) + cmd->length);
            break;
        case UI_DRAW_SAME_LINE:
            igSameLine();
            break;
        case UI_DRAW_GROUP:
            igBeginGroup();
            break;
        case UI_DRAW_GROUP_END:
            igEndGroup();
            break;
        case UI_DRAW_SEPARATOR:
            igSeparator();
            break;
        case UI_DRAW_SPACE:
            igDummy((ImVec2){ 0.0f, (cmd->flags & UI_DRAW_LOOKS_HEIGHT) ? look->space : cmd->h });
            break;
        }
    }
    if (view->error[0] != '\0') {
        draw_error(look, view->error);
    }
    return pass.rendered;
}

void ui_render_focus(bool focused)
{
    ImGuiIO *io = igGetIO();
    if (!focused) {
        ImGuiIO_ClearEventsQueue(io);
        ImGuiIO_ClearInputKeys(io);
        ImGuiIO_ClearInputMouse(io);
    }
    ImGuiIO_AddFocusEvent(io, focused);
}
