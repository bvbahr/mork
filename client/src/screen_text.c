#include "screen_text.h"

#include <stdarg.h>
#include <stdio.h>

#include "cimgui.h"

static ImU32 packed(const float colour[3])
{
    return igColorConvertFloat4ToU32((ImVec4){ colour[0], colour[1], colour[2], 1.0f });
}

ScreenText screen_text_begin(void)
{
    const ImGuiViewport *viewport = igGetMainViewport();
    return (ScreenText){
        .x = viewport->Pos.x + igCalcTextSize("M").x,
        .y = viewport->Pos.y + igGetTextLineHeight(),
        .colour = { 1.0f, 1.0f, 1.0f },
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
    /* The windows' backing, from the line's top to the next's, so that the lines of a block back
       onto one another without overlapping, and padded at the sides as a framed label is. */
    float line_height = igGetTextLineHeight();
    float pad = igGetStyle()->FramePadding.x;
    ImVec2 min = { text->x - pad, text->y };
    ImVec2 max = { text->x + igCalcTextSize(line).x + pad, text->y + line_height };
    ImDrawList_AddRectFilled(list, min, max, igGetColorU32(ImGuiCol_WindowBg));
    ImDrawList_AddText(list, (ImVec2){ text->x, text->y }, packed(text->colour), line);
    screen_text_gap(text);
}

void screen_text_gap(ScreenText *text)
{
    text->y += igGetTextLineHeight();
}

void screen_text_mark(const char *mark, const float colour[3])
{
    const ImGuiViewport *viewport = igGetMainViewport();
    ImVec2 size = igCalcTextSize(mark);
    ImVec2 at = {
        viewport->Pos.x + (viewport->Size.x - size.x) * 0.5f,
        viewport->Pos.y + (viewport->Size.y - size.y) * 0.5f,
    };
    ImDrawList_AddText(igGetBackgroundDrawList(), at, packed(colour), mark);
}
