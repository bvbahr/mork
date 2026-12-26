#include "crack_pattern.h"

#include <math.h>

/* A set of walls: eight points, one in each eighth of the unit cube, and each wall's number. */
typedef struct Cells {
    float seeds[8][3];
    /* By the two cells a wall divides; 0 where it is always drawn. */
    float numbers[8][8];
} Cells;

/* A set's walls as a face across one axis measures them, worked out once as every texel needs the
   same: by the cell a point is in and the one over the wall, the point lies `at` less its product
   with `normal` from the wall along the face, and the stages that draw the wall are the bits of
   `stages`. */
typedef struct Walls {
    float normal[8][8][3];
    float at[8][8];
    unsigned stages[8][8];
} Walls;

/* A variant's walls: the first set, and that of each of its cells. */
typedef struct Variant {
    Cells first, second[8];
} Variant;

/* The points of a row of texels, which differ along one axis alone: a row is taken at once, as what
   the other two give a distance is then worked out once. */
typedef struct Row {
    int along;
    /* Along the other two axes; `at[along]` is unread. */
    float at[3];
    float x[CRACK_TEXELS];
} Row;
/* The distances by the set of stages that draw the wall they are to. */
constexpr int STAGE_SETS = 1 << MORK_CRACK_STAGES;
typedef float Away[STAGE_SETS][CRACK_TEXELS];

static uint32_t mixed(uint32_t x)
{
    x ^= x >> 16;
    x *= 0x7feb352dU;
    x ^= x >> 15;
    x *= 0x846ca68bU;
    x ^= x >> 16;
    return x;
}

/* In [0, 1), the same for the same three. */
static float thrown(uint32_t variant, uint32_t set, uint32_t what)
{
    return (float)(mixed(mixed(mixed(variant + 1) ^ set) ^ what) >> 8) / 16777216.0F;
}

/* The walls of set `set` of `variant`. Of a `spined` set, all round two opposite eighths' cells are
   drawn at any density: every face holds one of the two, whose outline crosses it as one line from
   edge to edge, so that no side of a cracked block looks whole or merely scratched. */
static Cells cells_of(uint32_t variant, uint32_t set, bool spined)
{
    Cells cells;
    for (uint32_t i = 0; i < 8; i++) {
        for (uint32_t axis = 0; axis < 3; axis++) {
            float half = (float)(i >> axis & 1U);
            cells.seeds[i][axis] = (half + 0.1F + 0.8F * thrown(variant, set, 64 + i * 3 + axis)) * 0.5F;
        }
    }
    uint32_t pivot = (uint32_t)(thrown(variant, set, 100) * 8.0F);
    for (uint32_t i = 0; i < 8; i++) {
        for (uint32_t j = 0; j < 8; j++) {
            bool spine = spined && (i == pivot || i == (pivot ^ 7U) || j == pivot || j == (pivot ^ 7U));
            uint32_t wall = (i < j ? i : j) * 8 + (i < j ? j : i);
            cells.numbers[i][j] = spine ? 0.0F : thrown(variant, set, wall);
        }
    }
    return cells;
}

/* The walls of `cells` across `flat`, their distances `scale` times as long, a stage drawing those
   whose number is below its `share`. */
static Walls walls_of(const Cells *cells, int flat, const float share[MORK_CRACK_STAGES], float scale)
{
    Walls walls = {};
    for (int near = 0; near < 8; near++) {
        for (int i = 0; i < 8; i++) {
            if (i == near) {
                continue;
            }
            float apart[3], whole = 0.0F, run = 0.0F, middle = 0.0F;
            for (int axis = 0; axis < 3; axis++) {
                apart[axis] = cells->seeds[i][axis] - cells->seeds[near][axis];
                middle += 0.5F * (cells->seeds[i][axis] + cells->seeds[near][axis]) * apart[axis];
                whole += apart[axis] * apart[axis];
                run += axis == flat ? 0.0F : apart[axis] * apart[axis];
            }
            /* No less than a sixteenth of the normal's run along the face. */
            float per = scale / sqrtf(fmaxf(run, whole / 256.0F));
            for (int axis = 0; axis < 3; axis++) {
                walls.normal[near][i][axis] = per * apart[axis];
            }
            walls.at[near][i] = per * middle;
            for (int stage = 0; stage < MORK_CRACK_STAGES; stage++) {
                walls.stages[near][i] |= cells->numbers[near][i] < share[stage] ? 1U << stage : 0U;
            }
        }
    }
    return walls;
}

/* Which cell of `cells` each of the points `from` up to `to` of `row` is in. */
static void cells_along(const Cells *cells, const Row *row, int from, int to, int near[CRACK_TEXELS])
{
    float nearest[CRACK_TEXELS];
    for (int c = from; c < to; c++) {
        nearest[c] = INFINITY;
        near[c] = 0;
    }
    int one = (row->along + 1) % 3, other = (row->along + 2) % 3;
    for (int i = 0; i < 8; i++) {
        const float *seed = cells->seeds[i];
        float x = seed[row->along];
        float rest = (row->at[one] - seed[one]) * (row->at[one] - seed[one])
                     + (row->at[other] - seed[other]) * (row->at[other] - seed[other]);
        for (int c = from; c < to; c++) {
            float apart = (row->x[c] - x) * (row->x[c] - x) + rest;
            near[c] = apart < nearest[c] ? i : near[c];
            nearest[c] = apart < nearest[c] ? apart : nearest[c];
        }
    }
}

/* Brings `away` down to how far each of the points `from` up to `to` of `row`, all in the cell `near`,
   lies from the nearest wall of `walls`: a wall's distance under the stages that draw it, taken once
   for them all. */
static void walls_along(const Walls *walls, int near, const Row *row, int from, int to, Away away)
{
    int one = (row->along + 1) % 3, other = (row->along + 2) % 3;
    for (int i = 0; i < 8; i++) {
        unsigned stages = walls->stages[near][i];
        if (stages == 0) {
            continue;
        }
        const float *normal = walls->normal[near][i];
        float base = walls->at[near][i] - row->at[one] * normal[one] - row->at[other] * normal[other];
        float slope = normal[row->along];
        for (int c = from; c < to; c++) {
            float distance = base - row->x[c] * slope;
            away[stages][c] = distance < away[stages][c] ? distance : away[stages][c];
        }
    }
}

/* One past the last of the points from `from` that are in the same cell as it. */
static int run_end(const int near[CRACK_TEXELS], int from, int to)
{
    int end = from + 1;
    while (end < to && near[end] == near[from]) {
        end++;
    }
    return end;
}

/* The distances along `row`: to the walls of the first set, and, where `again`, to those of the set in
   each of its cells, at half the size. */
static void row_away(const Variant *variant, const Walls *first, const Walls second[8], bool again, const Row *row,
                     Away away)
{
    int near[CRACK_TEXELS], within_near[CRACK_TEXELS];
    cells_along(&variant->first, row, 0, CRACK_TEXELS, near);
    for (int from = 0, to; from < CRACK_TEXELS; from = to) {
        to = run_end(near, from, CRACK_TEXELS);
        int cell = near[from];
        walls_along(first, cell, row, from, to, away);
        if (!again) {
            continue;
        }
        const float *seed = variant->first.seeds[cell];
        Row within = { .along = row->along };
        for (int axis = 0; axis < 3; axis++) {
            within.at[axis] = (row->at[axis] - seed[axis]) * 2.0F + 0.5F;
        }
        for (int c = from; c < to; c++) {
            within.x[c] = (row->x[c] - seed[row->along]) * 2.0F + 0.5F;
        }
        cells_along(&variant->second[cell], &within, from, to, within_near);
        for (int start = from, end; start < to; start = end) {
            end = run_end(within_near, start, to);
            walls_along(&second[cell], within_near[start], &within, start, end, away);
        }
    }
}

/* The texels of the face of `variant` on `side` of the axis `axis`, whose walls are `first` and
   `second`. */
static void make_face(uint8_t *texels, const Variant *variant, const Walls *first, const Walls second[8], bool again,
                      int axis, int side)
{
    int along = (axis + 1) % 3, across = (axis + 2) % 3;
    Row p = { .along = along };
    p.at[axis] = (float)side;
    for (int c = 0; c < CRACK_TEXELS; c++) {
        p.x[c] = (float)c / (CRACK_TEXELS - 1);
    }
    for (int row = 0; row < CRACK_TEXELS; row++) {
        p.at[across] = (float)row / (CRACK_TEXELS - 1);
        Away away;
        for (int stages = 1; stages < STAGE_SETS; stages++) {
            for (int c = 0; c < CRACK_TEXELS; c++) {
                away[stages][c] = (float)CRACK_REACH;
            }
        }
        row_away(variant, first, second, again, &p, away);
        uint8_t *line = &texels[(size_t)row * CRACK_TEXELS * 4];
        for (int stage = 0; stage < 4; stage++) {
            float nearest[CRACK_TEXELS];
            for (int c = 0; c < CRACK_TEXELS; c++) {
                nearest[c] = stage < MORK_CRACK_STAGES ? (float)CRACK_REACH : 0.0F;
            }
            for (int stages = 1; stages < STAGE_SETS; stages++) {
                if ((stages >> stage & 1) != 0) {
                    for (int c = 0; c < CRACK_TEXELS; c++) {
                        nearest[c] = away[stages][c] < nearest[c] ? away[stages][c] : nearest[c];
                    }
                }
            }
            for (int c = 0; c < CRACK_TEXELS; c++) {
                float distance = nearest[c] > 0.0F ? nearest[c] : 0.0F;
                line[c * 4 + stage] = (uint8_t)(distance * (255.0F / (float)CRACK_REACH) + 0.5F);
            }
        }
    }
}

void crack_pattern_make(uint8_t *texels, const float density[MORK_CRACK_STAGES])
{
    float share[MORK_CRACK_STAGES], half_share[MORK_CRACK_STAGES];
    bool again = false;
    for (int stage = 0; stage < MORK_CRACK_STAGES; stage++) {
        share[stage] = 2.0F * density[stage];
        half_share[stage] = share[stage] - 1.0F;
        again = again || half_share[stage] > 0.0F;
    }
    for (uint32_t index = 0; index < CRACK_VARIANTS; index++) {
        Variant variant = { .first = cells_of(index, 0, true) };
        for (uint32_t cell = 0; cell < 8; cell++) {
            variant.second[cell] = cells_of(index, 1 + cell, false);
        }
        for (int axis = 0; axis < 3; axis++) {
            Walls first = walls_of(&variant.first, axis, share, 1.0F);
            Walls second[8];
            for (int cell = 0; cell < 8; cell++) {
                second[cell] = walls_of(&variant.second[cell], axis, half_share, 0.5F);
            }
            for (int side = 0; side < 2; side++) {
                size_t layer = (size_t)index * 6 + (size_t)axis * 2 + (size_t)side;
                make_face(&texels[layer * CRACK_TEXELS * CRACK_TEXELS * 4], &variant, &first, second, again, axis,
                          side);
            }
        }
    }
}
