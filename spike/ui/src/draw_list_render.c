#include "draw_list_render.h"

#include <float.h>
#include <stdio.h>

#include "cimgui.h"
#include "clocks.h"
#include "draw_pass.h"

// Where an unplaced window first opens, cascading by slot.
static const float FIRST_POS = 20.0f, CASCADE = 40.0f;
static const float HUD_BACKGROUND_ALPHA = 0.55f;

static void add_event(DrawPass *pass, UiEvent event) {
    DrawInput *input = pass->input;
    if (input->event_count == DRAW_INPUT_MAX_EVENTS) {
        input->events_dropped++;
        return;
    }
    event.at_ns = clock_wall_ns();
    input->events[input->event_count++] = event;
}

void draw_pass_event(DrawPass *pass, UiEventKind kind, uint64_t id, uint64_t target) {
    add_event(pass, (UiEvent){.kind = kind, .id = id, .target = target});
}

void draw_pass_drop(DrawPass *pass, uint64_t source, uint64_t target, UiDrop drop) {
    add_event(pass, (UiEvent){.kind = UI_EVENT_DROP, .id = source, .target = target, .drop = drop});
}

void draw_pass_clicks(DrawPass *pass, uint64_t id, bool clicked) {
    if (clicked) draw_pass_event(pass, UI_EVENT_CLICK, id, 0);
    if (igIsItemHovered(0) && igIsMouseDoubleClicked(ImGuiMouseButton_Left)) {
        draw_pass_event(pass, UI_EVENT_DOUBLE_CLICK, id, 0);
    }
}

static void add_change(DrawPass *pass, uint64_t id, const char *text) {
    UiEvent event = {.kind = UI_EVENT_CHANGE, .id = id};
    snprintf(event.text, sizeof event.text, "%s", text);
    add_event(pass, event);
}

void draw_pass_locate(DrawPass *pass, uint64_t id) {
    for (int i = 0; i < pass->input->locate_count; i++) {
        DrawLocator *locator = &pass->input->locate[i];
        if (locator->id != id || locator->cell_x >= 0) continue;
        ImVec2 min = igGetItemRectMin();
        ImVec2 max = igGetItemRectMax();
        locator->found = true;
        locator->x = (min.x + max.x) * 0.5f;
        locator->y = (min.y + max.y) * 0.5f;
    }
}

void draw_pass_locate_cells(DrawPass *pass, uint64_t id, float left, float top, float cell) {
    for (int i = 0; i < pass->input->locate_count; i++) {
        DrawLocator *locator = &pass->input->locate[i];
        if (locator->id != id || locator->cell_x < 0) continue;
        locator->found = true;
        locator->x = left + ((float)locator->cell_x + 0.5f) * cell;
        locator->y = top + ((float)locator->cell_y + 0.5f) * cell;
    }
}

static const char *cmd_text(const DrawPass *pass, const DrawCmd *cmd) {
    return pass->list->text + cmd->text;
}

// --- windows ----------------------------------------------------------------------------------

static void place_window(const DrawWindowPlacement *placement, unsigned slot, ImGuiWindowFlags *flags) {
    if (placement->flags & DRAW_WINDOW_PLACED) {
        const ImGuiViewport *viewport = igGetMainViewport();
        ImVec2 pos = {
            viewport->WorkPos.x + placement->anchor[0] * viewport->WorkSize.x + placement->offset[0],
            viewport->WorkPos.y + placement->anchor[1] * viewport->WorkSize.y + placement->offset[1],
        };
        igSetNextWindowPosEx(pos, ImGuiCond_Always, (ImVec2){placement->anchor[0], placement->anchor[1]});
    } else {
        float pos = FIRST_POS + CASCADE * (float)slot;
        igSetNextWindowPos((ImVec2){pos, pos}, ImGuiCond_FirstUseEver);
    }
    if (placement->flags & DRAW_WINDOW_SIZED) {
        ImVec2 size = {placement->size[0], placement->size[1]};
        if (placement->flags & DRAW_WINDOW_FILL) {
            const ImVec2 screen = igGetMainViewport()->WorkSize;
            size = (ImVec2){size.x * screen.x, size.y * screen.y};
        }
        igSetNextWindowSize(size, ImGuiCond_Always);
    } else {
        *flags |= ImGuiWindowFlags_AlwaysAutoResize;
    }
    if (placement->flags & DRAW_WINDOW_BARE) {
        *flags |= ImGuiWindowFlags_NoTitleBar | ImGuiWindowFlags_NoResize | ImGuiWindowFlags_NoMove
                | ImGuiWindowFlags_NoSavedSettings | ImGuiWindowFlags_NoFocusOnAppearing | ImGuiWindowFlags_NoNav;
        igSetNextWindowBgAlpha(HUD_BACKGROUND_ALPHA);
    }
}

// False when the window is collapsed and its contents are to be skipped.
static bool begin_window(DrawPass *pass, const DrawCmd *cmd, unsigned scope) {
    // "###" keys the window by scope and slot alone, so its title may change freely.
    char name[DRAW_LIST_MAX_TITLE + 32];
    snprintf(name, sizeof name, "%.*s###s%uw%u", (int)cmd->length, cmd_text(pass, cmd), scope, (unsigned)cmd->slot);
    ImGuiWindowFlags flags = 0;
    place_window(&pass->list->windows[cmd->slot], cmd->slot, &flags);
    if (!igBegin(name, NULL, flags)) {
        igEnd();
        return false;
    }
    if (pass->disabled) igBeginDisabled(true);
    return true;
}

static void end_window(const DrawPass *pass) {
    if (pass->disabled) igEndDisabled();
    igEnd();
}

// --- leaves -----------------------------------------------------------------------------------

static void draw_text(const DrawPass *pass, const DrawCmd *cmd) {
    const char *text = cmd_text(pass, cmd);
    if (cmd->flags & DRAW_FLAG_COLOR) igPushStyleColor(ImGuiCol_Text, cmd->color);
    igTextUnformattedEx(text, text + cmd->length);
    if (cmd->flags & DRAW_FLAG_COLOR) igPopStyleColor();
}

static void draw_button(DrawPass *pass, const DrawCmd *cmd) {
    // The node id seeds the ImGui id and "###" drops the label from it, so a label can change
    // without losing a press. A 64-bit build keeps the whole id in the pointer.
    char label[DRAW_LIST_MAX_LABEL + 8];
    snprintf(label, sizeof label, "%.*s###b", (int)cmd->length, cmd_text(pass, cmd));
    igPushIDPtr((const void *)(uintptr_t)cmd->id);
    bool disabled = cmd->flags & DRAW_FLAG_DISABLED;
    if (disabled) igBeginDisabled(true);
    bool clicked = igButton(label) && !disabled;
    if (disabled) igEndDisabled();
    // A disabled button still shows its tooltip, which may say why it is.
    pass->item_hovered = igIsItemHovered(ImGuiHoveredFlags_AllowWhenDisabled);
    if (cmd->flags & DRAW_FLAG_MENU && !pass->disabled) igOpenPopupOnItemClick("##menu", ImGuiPopupFlags_MouseButtonRight);
    igPopID();
    draw_pass_locate(pass, cmd->id);
    // A button outside any window escapes the window's disabled block.
    if (clicked && !pass->disabled) draw_pass_event(pass, UI_EVENT_CLICK, cmd->id, 0);
}

static void draw_menu_item(DrawPass *pass, const DrawCmd *cmd) {
    char label[DRAW_LIST_MAX_LABEL + 8];
    snprintf(label, sizeof label, "%.*s###m", (int)cmd->length, cmd_text(pass, cmd));
    igPushIDPtr((const void *)(uintptr_t)cmd->id);
    bool clicked = igMenuItem(label);
    igPopID();
    draw_pass_locate(pass, cmd->id);
    if (clicked && !pass->disabled) draw_pass_event(pass, UI_EVENT_CLICK, cmd->id, 0);
}

static void draw_bar(const DrawPass *pass, const DrawCmd *cmd) {
    char overlay[DRAW_LIST_MAX_LABEL + 1];
    snprintf(overlay, sizeof overlay, "%.*s", (int)cmd->length, cmd_text(pass, cmd));
    float amount = cmd->amount;
    if (cmd->flags & DRAW_FLAG_TIMED) {
        // Filled by the render thread's clock, so it moves every frame between script frames.
        amount = (float)((clock_seconds() - (double)cmd->amount) / ((double)cmd->value / 1000.0));
        amount = amount < 0.0f ? 0.0f : amount > 1.0f ? 1.0f : amount;
    }
    if (cmd->flags & DRAW_FLAG_COLOR) igPushStyleColor(ImGuiCol_PlotHistogram, cmd->color);
    ImVec2 size = {cmd->w < 0.0f ? -FLT_MIN : cmd->w, cmd->h};
    igProgressBar(amount, size, cmd->length > 0 ? overlay : "");
    if (cmd->flags & DRAW_FLAG_COLOR) igPopStyleColor();
}

static void draw_action(DrawPass *pass, const DrawCmd *cmd) {
    const char *text = cmd_text(pass, cmd);
    char label[DRAW_LIST_MAX_LABEL + 8];
    snprintf(label, sizeof label, "%.*s###a", (int)cmd->value, text);
    bool disabled = cmd->flags & DRAW_FLAG_DISABLED;
    igPushIDPtr((const void *)(uintptr_t)cmd->id);
    if (disabled) igBeginDisabled(true);
    bool clicked = igSelectableEx(label, false, 0, (ImVec2){0.0f, 0.0f}) && !disabled;
    if (disabled) igEndDisabled();
    pass->item_hovered = igIsItemHovered(ImGuiHoveredFlags_AllowWhenDisabled);
    igPopID();
    // The detail at the row's right, dimmed as the label is.
    const char *detail = text + cmd->value, *end = text + cmd->length;
    if (detail < end) {
        ImVec2 max = igGetItemRectMax(), min = igGetItemRectMin();
        float across = igCalcTextSizeEx(detail, end, false, -1.0f).x;
        uint32_t color = igGetColorU32(disabled ? ImGuiCol_TextDisabled : ImGuiCol_Text);
        // Inside the selectable's frame, which reaches half the item spacing past the row.
        float right = max.x - igGetStyle()->ItemSpacing.x;
        ImDrawList_AddTextEx(igGetWindowDrawList(), (ImVec2){right - across, min.y}, color, detail, end);
    }
    draw_pass_locate(pass, cmd->id);
    if (clicked && !pass->disabled) draw_pass_event(pass, UI_EVENT_CLICK, cmd->id, 0);
}

// The input's text, kept across frames; a new input takes a free one, else the last.
static DrawText *input_text(DrawInput *input, uint64_t id) {
    DrawText *free_text = NULL;
    for (int i = 0; i < DRAW_INPUT_MAX_TEXTS; i++) {
        if (input->texts[i].id == id) return &input->texts[i];
        if (!free_text && input->texts[i].id == 0) free_text = &input->texts[i];
    }
    DrawText *text = free_text ? free_text : &input->texts[DRAW_INPUT_MAX_TEXTS - 1];
    *text = (DrawText){.id = id};
    return text;
}

static void draw_input(DrawPass *pass, const DrawCmd *cmd) {
    char hint[DRAW_LIST_MAX_LABEL + 1];
    snprintf(hint, sizeof hint, "%.*s", (int)cmd->length, cmd_text(pass, cmd));
    DrawText *text = input_text(pass->input, cmd->id);
    igPushIDPtr((const void *)(uintptr_t)cmd->id);
    igSetNextItemWidth(cmd->w > 0.0f ? cmd->w : -FLT_MIN);
    bool changed = igInputTextWithHint("##input", hint, text->text, sizeof text->text, 0);
    igPopID();
    draw_pass_locate(pass, cmd->id);
    if (changed && !pass->disabled) add_change(pass, cmd->id, text->text);
}

// --- blocks -----------------------------------------------------------------------------------

// Each returns false when the block's contents are to be skipped, its end included.

static bool begin_grid(const DrawCmd *cmd) {
    igPushIDPtr((const void *)(uintptr_t)cmd->id);
    // As wide as its cells: filling the width left would grow an auto-sized window without end.
    if (igBeginTable("##grid", cmd->value, ImGuiTableFlags_SizingFixedFit | ImGuiTableFlags_NoHostExtendX)) return true;
    igPopID();
    return false;
}

static bool begin_child(const DrawCmd *cmd) {
    igPushIDPtr((const void *)(uintptr_t)cmd->id);
    // A side left at 0 fits the contents, for the same reason as a grid's width.
    ImGuiChildFlags flags = cmd->flags & DRAW_FLAG_BORDER ? ImGuiChildFlags_Borders : 0;
    if (cmd->w <= 0.0f) flags |= ImGuiChildFlags_AutoResizeX;
    if (cmd->h <= 0.0f) flags |= ImGuiChildFlags_AutoResizeY;
    if (igBeginChild("##child", (ImVec2){cmd->w, cmd->h}, flags, 0)) return true;
    igEndChild();  // owed whatever BeginChild returned
    igPopID();
    return false;
}

// The panes as a table of one row, its columns' borders the splitters; each pane a scroll region
// as tall as the space left, less what goes below.
static bool begin_panes(DrawPass *pass, uint32_t index) {
    // A pane under some pixels tall would not show a row.
    const float MIN_HEIGHT = 48.0f;
    const DrawCmd *cmd = &pass->list->cmds[index];
    if (pass->pane_depth == DRAW_LIST_MAX_DEPTH || cmd->value == 0) return false;
    float height = igGetContentRegionAvail().y - cmd->h;
    pass->pane_heights[pass->pane_depth] = height > MIN_HEIGHT ? height : MIN_HEIGHT;
    igPushIDPtr((const void *)(uintptr_t)cmd->id);
    ImGuiTableFlags flags = ImGuiTableFlags_Resizable | ImGuiTableFlags_BordersInnerV | ImGuiTableFlags_SizingStretchProp;
    if (!igBeginTableEx("##panes", cmd->value, flags, (ImVec2){0.0f, 0.0f}, 0.0f)) {
        igPopID();
        return false;
    }
    for (uint32_t i = index + 1; i < cmd->end; i++) {
        const DrawCmd *pane = &pass->list->cmds[i];
        if (pane->op != DRAW_PANE) continue;
        igTableSetupColumnEx("", ImGuiTableColumnFlags_WidthStretch, pane->amount, 0);
        i = pane->end;
    }
    pass->pane_depth++;
    return true;
}

static void end_panes(DrawPass *pass) {
    pass->pane_depth--;
    igEndTable();
    igPopID();
}

static bool begin_pane(DrawPass *pass, const DrawCmd *cmd) {
    igTableNextColumn();
    igPushIDPtr((const void *)(uintptr_t)cmd->id);
    float height = pass->pane_heights[pass->pane_depth - 1];
    // It scrolls down only: scrolling across, it would let what fills its width widen it for
    // good, and its splitter makes room for what is wide instead. The arrow keys cross from pane
    // to pane as if the panes were one.
    if (igBeginChild("##pane", (ImVec2){0.0f, height}, ImGuiChildFlags_NavFlattened, 0)) return true;
    igEndChild();
    igPopID();
    return false;
}

static bool begin_tooltip(const DrawPass *pass) {
    // While something is dragged, the drag's own preview is the tooltip.
    return pass->item_hovered && !pass->disabled && !igGetDragDropPayload() && igBeginTooltip();
}

static bool begin_menu(const DrawCmd *cmd) {
    igPushIDPtr((const void *)(uintptr_t)cmd->id);
    if (igBeginPopup("##menu", 0)) return true;
    igPopID();
    return false;
}

void draw_list_render(const DrawList *list, unsigned scope, bool disabled, DrawInput *input) {
    const ImVec4 red = {1.0f, 0.35f, 0.35f, 1.0f};
    DrawPass pass = {.list = list, .disabled = disabled, .input = input};
    input->event_count = 0;
    input->events_dropped = 0;
    input->preview_ns = 0;
    input->previews = 0;
    if (!draw_pass_dragged()) input->drag_source = 0;
    for (uint32_t i = 0; i < list->cmd_count; i++) {
        const DrawCmd *cmd = &list->cmds[i];
        bool open = true;
        switch ((DrawOp)cmd->op) {
        case DRAW_WINDOW: open = begin_window(&pass, cmd, scope); break;
        case DRAW_WINDOW_END: end_window(&pass); break;
        case DRAW_TEXT: draw_text(&pass, cmd); break;
        case DRAW_BUTTON: draw_button(&pass, cmd); break;
        case DRAW_BAD: igTextColored(red, "%.*s", (int)cmd->length, cmd_text(&pass, cmd)); break;
        case DRAW_SAME_LINE: igSameLineEx(0.0f, cmd->w); break;
        case DRAW_GROUP: igBeginGroup(); break;
        case DRAW_GROUP_END: igEndGroup(); break;
        case DRAW_GRID: open = begin_grid(cmd); break;
        case DRAW_GRID_CELL: igTableNextColumn(); break;
        case DRAW_GRID_END: igEndTable(); igPopID(); break;
        case DRAW_CHILD: open = begin_child(cmd); break;
        case DRAW_CHILD_END: igEndChild(); igPopID(); break;
        case DRAW_SEPARATOR: igSeparator(); break;
        case DRAW_SPACE: igDummy((ImVec2){cmd->w, cmd->h}); break;
        case DRAW_BAR: draw_bar(&pass, cmd); break;
        case DRAW_SLOT: draw_slot(&pass, cmd); break;
        case DRAW_TOOLTIP: open = begin_tooltip(&pass); break;
        case DRAW_TOOLTIP_END: igEndTooltip(); break;
        case DRAW_MENU: open = begin_menu(cmd); break;
        case DRAW_MENU_END: igEndPopup(); igPopID(); break;
        case DRAW_MENU_ITEM: draw_menu_item(&pass, cmd); break;
        case DRAW_ITEM_GRID: draw_item_grid_begin(&pass, i); break;
        case DRAW_ITEM_GRID_END: draw_item_grid_end(&pass); break;
        case DRAW_ITEM: draw_grid_item(&pass, i); break;
        case DRAW_PILE: draw_pile_begin(&pass, i); break;
        case DRAW_PILE_END: draw_pile_end(&pass); break;
        case DRAW_ENTRY: draw_pile_entry(&pass, cmd); break;
        case DRAW_PANES: open = begin_panes(&pass, i); break;
        case DRAW_PANES_END: end_panes(&pass); break;
        case DRAW_PANE: open = begin_pane(&pass, cmd); break;
        case DRAW_PANE_END: igEndChild(); igPopID(); break;
        case DRAW_ACTION: draw_action(&pass, cmd); break;
        case DRAW_INPUT: draw_input(&pass, cmd); break;
        }
        // Skips to the block's end; the loop then steps past it.
        if (!open) i = cmd->end;
    }
    draw_pass_free_ghost(&pass);
}
