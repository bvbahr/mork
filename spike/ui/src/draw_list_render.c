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
    // Pressed by the keyboard, it is a click whatever the mouse did before.
    bool ends_double = igIsMouseReleased(ImGuiMouseButton_Left) && igGetIO()->MouseClickedLastCount[ImGuiMouseButton_Left] >= 2;
    if (clicked && !ends_double) draw_pass_event(pass, UI_EVENT_CLICK, id, 0);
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

// Text centred over the last item, outlined in dark so it reads over a fill and its background.
static void draw_centred_text(const char *text, const char *end) {
    static const ImVec2 OUTLINE[] = {{-1.0f, 0.0f}, {1.0f, 0.0f}, {0.0f, -1.0f}, {0.0f, 1.0f}};
    const uint32_t SHADOW = 0xD0000000u;
    ImVec2 min = igGetItemRectMin(), max = igGetItemRectMax();
    ImVec2 size = igCalcTextSizeEx(text, end, false, -1.0f);
    ImVec2 at = {(float)(int)((min.x + max.x - size.x) * 0.5f), (float)(int)((min.y + max.y - size.y) * 0.5f)};
    ImDrawList *dl = igGetWindowDrawList();
    ImDrawList_PushClipRect(dl, min, max, true);
    for (size_t i = 0; i < sizeof OUTLINE / sizeof OUTLINE[0]; i++) {
        ImDrawList_AddTextEx(dl, (ImVec2){at.x + OUTLINE[i].x, at.y + OUTLINE[i].y}, SHADOW, text, end);
    }
    ImDrawList_AddTextEx(dl, at, igGetColorU32(ImGuiCol_Text), text, end);
    ImDrawList_PopClipRect(dl);
}

static void draw_bar(const DrawPass *pass, const DrawCmd *cmd) {
    float amount = cmd->amount;
    if (cmd->flags & DRAW_FLAG_TIMED) {
        // Filled by the render thread's clock, so it moves every frame between script frames.
        double elapsed = (double)cmd->amount + (clock_seconds() - pass->list->view_time);
        amount = (float)(elapsed / ((double)cmd->value / 1000.0));
        amount = amount < 0.0f ? 0.0f : amount > 1.0f ? 1.0f : amount;
    }
    if (cmd->flags & DRAW_FLAG_COLOR) igPushStyleColor(ImGuiCol_PlotHistogram, cmd->color);
    ImVec2 size = {cmd->w < 0.0f ? -FLT_MIN : cmd->w, cmd->h};
    // Its text stays still in the middle, where ImGui's own would follow the fill.
    igProgressBar(amount, size, "");
    if (cmd->flags & DRAW_FLAG_COLOR) igPopStyleColor();
    const char *text = cmd_text(pass, cmd);
    if (cmd->length > 0) draw_centred_text(text, text + cmd->length);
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

// Lets go of the texts of inputs the list no longer has, drawn or not, so a new input finds one
// free: the build caps a list's inputs at the texts there are.
static void release_texts(const DrawList *list, DrawInput *input) {
    bool kept[DRAW_LIST_MAX_INPUTS] = {false};
    for (uint32_t i = 0; i < list->cmd_count; i++) {
        if (list->cmds[i].op != DRAW_INPUT) continue;
        for (int t = 0; t < DRAW_LIST_MAX_INPUTS; t++) kept[t] |= input->texts[t].id == list->cmds[i].id;
    }
    for (int t = 0; t < DRAW_LIST_MAX_INPUTS; t++) {
        if (!kept[t]) input->texts[t] = (DrawText){0};
    }
}

// The input's text, kept across frames; NULL only past the cap the build keeps to.
static DrawText *input_text(DrawInput *input, uint64_t id) {
    DrawText *free_text = NULL;
    for (int i = 0; i < DRAW_LIST_MAX_INPUTS; i++) {
        if (input->texts[i].id == id) return &input->texts[i];
        if (!free_text && input->texts[i].id == 0) free_text = &input->texts[i];
    }
    if (free_text) *free_text = (DrawText){.id = id};
    return free_text;
}

static void draw_input(DrawPass *pass, const DrawCmd *cmd) {
    char hint[DRAW_LIST_MAX_LABEL + 1];
    snprintf(hint, sizeof hint, "%.*s", (int)cmd->length, cmd_text(pass, cmd));
    DrawText *text = input_text(pass->input, cmd->id);
    if (!text) return;
    igPushIDPtr((const void *)(uintptr_t)cmd->id);
    igSetNextItemWidth(cmd->w > 0.0f ? cmd->w : -FLT_MIN);
    bool changed = igInputTextWithHint("##input", hint, text->text, sizeof text->text, 0);
    igPopID();
    draw_pass_locate(pass, cmd->id);
    if (changed && !pass->disabled) add_change(pass, cmd->id, text->text);
}

// --- blocks -----------------------------------------------------------------------------------

// Each returns false when the block's contents are to be skipped, its end included.

// Whether another table may open inside those open, as the build already made sure.
static bool table_room(const DrawPass *pass) {
    return pass->tables < DRAW_LIST_MAX_TABLES;
}

static bool begin_grid(DrawPass *pass, const DrawCmd *cmd) {
    if (!table_room(pass)) return false;
    igPushIDPtr((const void *)(uintptr_t)cmd->id);
    // As wide as its cells: filling the width left would grow an auto-sized window without end.
    if (igBeginTable("##grid", cmd->value, ImGuiTableFlags_SizingFixedFit | ImGuiTableFlags_NoHostExtendX)) {
        pass->tables++;
        return true;
    }
    igPopID();
    return false;
}

static void end_table(DrawPass *pass) {
    pass->tables--;
    igEndTable();
    igPopID();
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

// The room the panes keyed `id` left below them when last drawn; a slot to keep it in when
// `claim` is set, else NULL for panes not drawn before.
static DrawPanesRoom *panes_room(DrawInput *input, uint64_t id, bool claim) {
    for (int i = 0; i < DRAW_INPUT_MAX_PANES_ROOMS; i++) {
        if (input->panes_rooms[i].id == id) return &input->panes_rooms[i];
    }
    if (!claim) return NULL;
    DrawPanesRoom *room = &input->panes_rooms[input->panes_room_next];
    input->panes_room_next = (input->panes_room_next + 1) % DRAW_INPUT_MAX_PANES_ROOMS;
    *room = (DrawPanesRoom){.id = id};
    return room;
}

// How many panes the :panes at `index` holds, their weights put in `weights` while they fit.
static int count_panes(const DrawPass *pass, uint32_t index, float weights[DRAW_LIST_MAX_PANES]) {
    const DrawCmd *cmd = &pass->list->cmds[index];
    int count = 0;
    for (uint32_t i = index + 1; i < cmd->end; i++) {
        const DrawCmd *pane = &pass->list->cmds[i];
        if (pane->op != DRAW_PANE) continue;
        if (count < DRAW_LIST_MAX_PANES) weights[count] = pane->amount;
        count++;
        i = pane->end;
    }
    return count;
}

// The panes as a table of one row, its columns' borders the splitters; each pane a scroll region
// as tall as the space left, less the room the panes took below that when last drawn: the
// table's edges and the footer. What grows below them pushes the window's contents down for the
// one frame it takes to be measured.
static bool begin_panes(DrawPass *pass, uint32_t index) {
    // A pane under some pixels tall would not show a row.
    const float MIN_HEIGHT = 48.0f;
    const DrawCmd *cmd = &pass->list->cmds[index];
    // Fewer than the build allows, as a bad :pane is noted in the pane before it instead.
    float weights[DRAW_LIST_MAX_PANES];
    int panes = count_panes(pass, index, weights);
    if (pass->panes_count == DRAW_LIST_MAX_DEPTH || panes == 0 || panes > DRAW_LIST_MAX_PANES || !table_room(pass)) {
        return false;
    }
    const DrawPanesRoom *room = panes_room(pass->input, cmd->id, false);
    float height = igGetContentRegionAvail().y - (room ? room->below : 0.0f);
    igPushIDPtr((const void *)(uintptr_t)cmd->id);
    ImGuiTableFlags flags = ImGuiTableFlags_Resizable | ImGuiTableFlags_BordersInnerV | ImGuiTableFlags_SizingStretchProp;
    float top = igGetCursorScreenPos().y;
    if (!igBeginTableEx("##panes", panes, flags, (ImVec2){0.0f, 0.0f}, 0.0f)) {
        igPopID();
        return false;
    }
    for (int i = 0; i < panes; i++) igTableSetupColumnEx("", ImGuiTableColumnFlags_WidthStretch, weights[i], 0);
    pass->tables++;
    pass->panes[pass->panes_count++] = (PanesPass){.id = cmd->id, .top = top, .height = height > MIN_HEIGHT ? height : MIN_HEIGHT};
    return true;
}

// Notes what the innermost panes took below their panes, now all of it is drawn.
static void measure_panes(DrawPass *pass) {
    const PanesPass *panes = &pass->panes[--pass->panes_count];
    float below = igGetCursorScreenPos().y - panes->top - panes->height;
    panes_room(pass->input, panes->id, true)->below = below > 0.0f ? below : 0.0f;
}

static void end_panes(DrawPass *pass, uint32_t index) {
    end_table(pass);
    // A footer follows straight after, when there is one.
    uint32_t next = index + 1;
    if (next < pass->list->cmd_count && pass->list->cmds[next].op == DRAW_FOOTER) {
        pass->panes[pass->panes_count - 1].footed = true;
    } else {
        measure_panes(pass);
    }
}

static void end_footer(DrawPass *pass, const DrawCmd *cmd) {
    igEndGroup();
    // Its panes were skipped when they are not the innermost still being measured.
    if (pass->panes_count == 0) return;
    const PanesPass *panes = &pass->panes[pass->panes_count - 1];
    if (panes->id == cmd->id && panes->footed) measure_panes(pass);
}

static bool begin_pane(DrawPass *pass, const DrawCmd *cmd) {
    igTableNextColumn();
    igPushIDPtr((const void *)(uintptr_t)cmd->id);
    float height = pass->panes[pass->panes_count - 1].height;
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
    release_texts(list, input);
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
        case DRAW_GRID: open = begin_grid(&pass, cmd); break;
        case DRAW_GRID_CELL: igTableNextColumn(); break;
        case DRAW_GRID_END: end_table(&pass); break;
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
        case DRAW_PANES_END: end_panes(&pass, i); break;
        case DRAW_PANE: open = begin_pane(&pass, cmd); break;
        case DRAW_PANE_END: igEndChild(); igPopID(); break;
        case DRAW_FOOTER: igBeginGroup(); break;
        case DRAW_FOOTER_END: end_footer(&pass, cmd); break;
        case DRAW_ACTION: draw_action(&pass, cmd); break;
        case DRAW_INPUT: draw_input(&pass, cmd); break;
        }
        // Skips to the block's end; the loop then steps past it.
        if (!open) i = cmd->end;
    }
    draw_pass_free_ghost(&pass);
}
