#include "dig.h"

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

bool dig_step(Dig *dig, Walk *walk, MorkCore *core, const MorkView *view, const MorkContent *content)
{
    /* The player is where the server has since put it elsewhere: nothing is aimed from where it was. */
    if (view->player.barred != 0) {
        dig_rest(dig);
        return true;
    }
    float looking[3];
    camera_facing(walk_yaw_radians(walk), walk_pitch_radians(walk), looking);
    if (mork_core_aim(core, looking, &dig->aim) != MorkResult_Ok) {
        return false;
    }
    uint64_t tick = view->clock_tick;
    if (due(dig->break_every, dig->scripted_to, tick)) {
        dig->wanted = DIG_BREAK;
    } else if (due(dig->place_every, dig->scripted_to, tick)) {
        dig->wanted = DIG_PLACE;
    }
    dig->scripted_to = tick;

    DigAct wanted = dig->wanted;
    dig->wanted = DIG_NOTHING;
    bool breaks = wanted == DIG_BREAK && dig->aim.hits;
    bool places = wanted == DIG_PLACE && dig->aim.places;
    if (!breaks && !places) {
        return true;
    }
    /* The look the core aimed along, which the server walks again to judge the build. */
    MorkBuild build = { .block = content->place_block, .place = places ? 1 : 0 };
    memcpy(build.at, places ? dig->aim.before : dig->aim.hit, sizeof build.at);
    memcpy(build.look, dig->aim.look, sizeof build.look);
    walk_build(walk, &build);
    dig->asked++;
    return true;
}

void dig_rest(Dig *dig)
{
    dig->aim = (MorkAim){};
    dig->wanted = DIG_NOTHING;
}
