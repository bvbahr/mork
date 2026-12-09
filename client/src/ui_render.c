#include "ui_render.h"

#include <float.h>
#include <stdio.h>

#include "cimgui.h"
#include "ui_font.h"

void ui_render_allocate_from(UiPool *pool)
{
    igSetAllocatorFunctions(ui_pool_imgui_alloc, ui_pool_imgui_free, pool);
}

bool ui_render_configure(const MorkUiLook *look)
{
    ImGuiIO *io = igGetIO();
    io->IniFilename = nullptr;
    io->LogFilename = nullptr;
    /* ImFontConfig's defaults, which its C++ constructor sets. The font is read in place, never
       copied into the draw heap nor freed, as it lives in the binary: Dear ImGui takes it through a
       pointer it does not write through. Its size is the text's for every frame. */
    ImFontConfig config = {
        .FontDataOwnedByAtlas = false,
        .GlyphMaxAdvanceX = FLT_MAX,
        .RasterizerMultiply = 1.0f,
        .RasterizerDensity = 1.0f,
        .ExtraSizeScale = 1.0f,
    };
    io->FontDefault = ImFontAtlas_AddFontFromMemoryTTF(io->Fonts, (void *)ui_font_ttf, (int)ui_font_ttf_bytes,
                                                       look->text, &config, nullptr);
    if (io->FontDefault == nullptr) {
        fprintf(stderr, "ui: the client's font does not load\n");
        return false;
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
        if (clicked) {
            rendered->intent = cmd->intent;
        }
        /* A window is laid out unseen on the frame it appears, where nothing can be pressed and
           its buttons are not yet where they will be. */
        if (igIsWindowAppearing()) {
            return;
        }
        ImVec2 min = igGetItemRectMin();
        ImVec2 max = igGetItemRectMax();
        rendered->pressable[cmd->intent] = true;
        rendered->at[cmd->intent][0] = (min.x + max.x) * 0.5f;
        rendered->at[cmd->intent][1] = (min.y + max.y) * 0.5f;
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
