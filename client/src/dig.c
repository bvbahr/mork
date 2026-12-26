#include "dig.h"

#include <stdio.h>
#include <string.h>

#include "camera.h"

/* Where a scripted player looks, in turns above level: down at ground it reaches on the flat. */
constexpr float SCRIPTED_PITCH_TURNS = -0.1f;

void dig_script(Dig *dig, Walk *walk, uint32_t break_every, uint32_t place_every)
{
    dig->break_every = break_every;
    dig->place_every = place_every;
    if (break_every != 0 || place_every != 0) {
        walk_pitch(walk, SCRIPTED_PITCH_TURNS);
    }
}

void dig_want(Dig *dig, DigAct act)
{
    dig->wanted = act;
}

/* Whether something done every `every` ticks falls due between the ticks `before` and `now`. */
static bool due(uint32_t every, uint64_t before, uint64_t now)
{
    return every != 0 && now / every != before / every;
}

/* Hands the walk the build the player or its script asked for, at what it was last shown to look at. */
static void build_wanted(Dig *dig, Walk *walk, uint64_t tick, const MorkContent *content)
{
    if (due(dig->break_every, dig->scripted_to, tick)) {
        dig->wanted = DIG_BREAK;
    } else if (due(dig->place_every, dig->scripted_to, tick)) {
        dig->wanted = DIG_PLACE;
    }
    dig->scripted_to = tick;

    bool breaks = dig->wanted == DIG_BREAK && dig->aim.hits;
    bool strikes_plant = dig->wanted == DIG_BREAK && !breaks && dig->aim.hits_plant;
    bool places = dig->wanted == DIG_PLACE && dig->aim.places;
    if (!breaks && !strikes_plant && !places) {
        return;
    }
    /* The look the core aimed along, which the server walks again to judge the build. */
    MorkBuild build = { .block = content->place_block, .place = places ? 1 : (strikes_plant ? 2 : 0) };
    if (strikes_plant) {
        build.at[0] = dig->aim.plant_col[0];
        build.at[1] = (int32_t)dig->aim.plant_cell;
        build.at[2] = dig->aim.plant_col[1];
    } else {
        memcpy(build.at, places ? dig->aim.before : dig->aim.hit, sizeof build.at);
    }
    memcpy(build.look, dig->aim.look, sizeof build.look);
    walk_build(walk, &build);
    dig->asked++;
}

bool dig_step(Dig *dig, Walk *walk, MorkCore *core, const MorkView *view, const MorkContent *content, Turn asked,
              float dt, uint64_t now_ms)
{
    /* The player is where the server has since put it elsewhere: nothing is aimed from where it was. */
    bool barred = view->player.barred != 0;
    /* Before the first aim there is nothing a click could be meant for, and a script's first build waits for it. */
    if (!barred && dig->aimed) {
        build_wanted(dig, walk, view->clock_tick, content);
    }
    dig_rest(dig);
    if (!walk_step(walk, core, view, content, asked, dt, now_ms)) {
        return false;
    }
    if (barred) {
        return true;
    }
    float looking[3];
    camera_facing(walk_yaw_radians(walk), walk_pitch_radians(walk), looking);
    if (mork_core_aim(core, looking, &dig->aim) != MorkResult_Ok) {
        fprintf(stderr, "the core gave an error for the player's aim\n");
        return false;
    }
    dig->aimed = true;
    return true;
}

void dig_rest(Dig *dig)
{
    dig->aim = (MorkAim){};
    dig->aimed = false;
    dig->wanted = DIG_NOTHING;
}
