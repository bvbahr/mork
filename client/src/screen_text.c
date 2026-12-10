#include "screen_text.h"

#include <stdarg.h>
#include <stdio.h>

#include "cimgui.h"

static ImU32 packed(const float colour[3])
{
    return igColorConvertFloat4ToU32((ImVec4){ colour[0], colour[1], colour[2], 1.0f });
}

ScreenText screen_text_begin(const MorkUiLook *look)
{
    const ImGuiViewport *viewport = igGetMainViewport();
    /* The margin is a character's width, and the backing reaches half of it past each end of a
       line, so both grow with the text. */
    float margin = igCalcTextSize("M").x;
    const float *backing = look->line_backing;
    return (ScreenText){
        .x = viewport->Pos.x + margin,
        .y = viewport->Pos.y + igGetTextLineHeight(),
        .colour = { look->line_colour[0], look->line_colour[1], look->line_colour[2] },
        .backing = { backing[0], backing[1], backing[2], backing[3] },
        .backing_pad = margin * 0.5f,
    };
}

void screen_text_colour(ScreenText *text, const float colour[3])
{
    for (int i = 0; i < 3; i++) {
        text->colour[i] = colour[i];
    }
}

void screen_text_line(ScreenText *text, const char *format, ...)
{
    char line[SCREEN_TEXT_LINE_BYTES];
    va_list args;
    va_start(args, format);
    vsnprintf(line, sizeof line, format, args);
    va_end(args);
    ImDrawList *list = igGetBackgroundDrawList();
    /* The backing runs from the line's top to the next's, so that the lines of a block back onto
       one another without overlapping. */
    const float *backing = text->backing;
    ImVec2 min = { text->x - text->backing_pad, text->y };
    ImVec2 max = { text->x + igCalcTextSize(line).x + text->backing_pad, text->y + igGetTextLineHeight() };
    ImU32 backed = igColorConvertFloat4ToU32((ImVec4){ backing[0], backing[1], backing[2], backing[3] });
    ImDrawList_AddRectFilled(list, min, max, backed);
    ImDrawList_AddText(list, (ImVec2){ text->x, text->y }, packed(text->colour), line);
    screen_text_gap(text);
}

void screen_text_gap(ScreenText *text)
{
    text->y += igGetTextLineHeight();
}

void screen_text_crosshair(const MorkUiLook *look, bool aimed)
{
    const MorkCrosshair *crosshair = &look->crosshair;
    if (!crosshair->shown) {
        return;
    }
    const char *mark = crosshair->glyph;
    const float *colour = aimed ? crosshair->aimed : crosshair->unaimed;
    const ImGuiViewport *viewport = igGetMainViewport();
    ImVec2 size = igCalcTextSize(mark);
    ImVec2 at = {
        viewport->Pos.x + (viewport->Size.x - size.x) * 0.5f,
        viewport->Pos.y + (viewport->Size.y - size.y) * 0.5f,
    };
    ImDrawList_AddText(igGetBackgroundDrawList(), at, packed(colour), mark);
}
