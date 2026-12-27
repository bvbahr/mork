// First building set for mork.deadvox: five whole plans (hut, house, barn, shop, block).
// Compiled to buildings.json (shared content); loot worth lives in server-local content.
// Materials follow task/walls-that-hold (2026-12-25): brick, concrete and stone hold
// against ordinary zombies; wood (8 hits), glass (2 hits), and ladder (4 hits) give way.
// Every doorway stands open (emits air) in the first playable version; operable doors live in slice/doors.

import { ids } from '../packs.ts';
import type { Band, BuildingsContent, Dir, LetterDef } from '../lib/buildings.ts';

const building = (name: string) => `${ids.buildingBlocks}:${name}`;
const manufactured = (name: string) => `${ids.manufacturedBlocks}:${name}`;
const structures = (name: string) => `${ids.structures}:${name}`;

const col = (...bands: Band[]): LetterDef => ({ column: { bands } });
const band = (from: number, to: number, role: string): Band => ({ from, to, role });
const door = (
  open_toward: Dir,
  hinge_toward: Dir,
  above: Band[],
  height = 4,
  role = 'door',
): LetterDef => ({ door: { height, open_toward, hinge_toward, role, above } });
const stair = (rise: number, ascend: Dir, role = 'stair'): LetterDef => ({
  stair: { rise, ascend, role },
});
const ladder = (facing: Dir, role = 'ladder'): LetterDef => ({ ladder: { facing, role } });

const OUTER_WALL = col(band(0, 6, 'outer'));
const GROUND_WALL = col(band(0, 2, 'foot'), band(2, 6, 'outer'));
const INNER_WALL = col(band(0, 5, 'inner'), band(5, 6, 'floor'));
const FLOOR_CELL = col(band(5, 6, 'floor'));
const OPEN_VOID = col();
const WINDOW = col(band(0, 2, 'sill'), band(2, 4, 'window'), band(4, 6, 'outer'));
const GROUND_WINDOW = col(band(0, 1, 'foot'), band(1, 2, 'sill'), band(2, 4, 'window'), band(4, 6, 'outer'));
const EXT_LINTEL: Band[] = [band(4, 6, 'outer')];
const INT_LINTEL: Band[] = [band(4, 5, 'inner'), band(5, 6, 'floor')];
const DECK_LINTEL: Band[] = [band(4, 5, 'inner'), band(5, 6, 'roof_deck')];

const buildings: BuildingsContent = {
  capacities: {
    plans: 16,
    storeys: 64,
    layouts: 32,
    looks: 32,
    letters_per_plan: 48,
    max_footprint: 32,
    max_storeys: 8,
    max_doors: 32,
    max_variants_per_plan: 256,
    max_placed_buildings: 4096,
  },
  plans: {
    // 1. HUT (4 m x 4 m, 1 storey, 1 room, pitched roof, timber).
    // First playable version: front doorway stands open (doors are in slice/doors); east window breaks through glass + wood sill, or any wood wall breaks (8 hits/vox).
    // Player out: front doorway, or breaking out through the east window (glass + wood sill) or timber wall (single-door trap if cornered).
    'mork.deadvox:hut': {
      width: 8,
      depth: 8,
      storey_height: 6,
      allow_mirror: true,
      front: 'pz',
      slab: { depth: 1, role: 'slab' },
      foundation: { max_depth: 8, role: 'foundation' },
      stretches: {},
      letters: {
        '#': GROUND_WALL,
        '.': OPEN_VOID,
        'w': GROUND_WINDOW,
        'D': door('nz', 'px', EXT_LINTEL),
      },
      storeys: {
        ground: {
          rows: [
            '########',
            '#......#',
            '#......w',
            '#......w',
            '#......#',
            '#......#',
            '#......#',
            '##DD####',
          ],
        },
      },
      layouts: {
        single: {
          weight: 1,
          storeys: ['ground'],
          roof: {
            pitched: {
              ridge_along: 'x',
              rise: 1,
              run: 1,
              overhang: 1,
              roof_role: 'roof',
              gable_role: 'gable',
              eave_role: 'outer',
              accessible: false,
              loft_windows: {},
            },
          },
        },
      },
      looks: {
        timber: {
          weight: 1,
          blocks: {
            outer: building('wood'),
            foot: building('wood'),
            sill: building('wood'),
            slab: building('wall_stone'),
            foundation: building('soiled_stone'),
            roof: building('slate'),
            gable: building('wood'),
            window: structures('glass'),
            door: building('wood'),
          },
        },
      },
    },

    // 2. HOUSE (8..10 m x 6 m, stretches x=[4,5] by 0..2, loft or 2-storey, brick, plaster or timber).
    // First playable version: front/back doorways stand open (doors are in slice/doors); ground windows have breakable glass + wood sill;
    //   horde climbs stair (2-st) or chews wood loft floor from below (loft).
    // Player out: aligned front/back doorways for straight sprint through, or breaking out through ground/upper/gable windows (glass + wood sill).
    'mork.deadvox:house': {
      width: 16,
      depth: 12,
      storey_height: 6,
      allow_mirror: true,
      front: 'pz',
      slab: { depth: 1, role: 'slab' },
      foundation: { max_depth: 8, role: 'foundation' },
      stretches: {
        bay: { axis: 'x', from: 4, width: 2, min_repeats: 0, max_repeats: 2 },
      },
      letters: {
        '#': GROUND_WALL,
        'H': OUTER_WALL,
        '+': INNER_WALL,
        '_': FLOOR_CELL,
        'o': OPEN_VOID,
        'w': GROUND_WINDOW,
        'W': WINDOW,
        'D': door('nz', 'px', EXT_LINTEL),
        'B': door('pz', 'px', EXT_LINTEL),
        'd': door('px', 'nz', INT_LINTEL),
        'L': ladder('px'),
        '1': stair(1, 'nz'),
        '2': stair(2, 'nz'),
        '3': stair(3, 'nz'),
        '4': stair(4, 'nz'),
        '5': stair(5, 'nz'),
      },
      storeys: {
        ground_loft: {
          rows: [
            '##ww##BB####ww##',
            '#_________+____#',
            '#_________+____w',
            '#_________+____w',
            '#_________d____#',
            '#_________d__oL#',
            '#_________+__oL#',
            '#_________+____#',
            '#_________+____w',
            '#_________+____w',
            '#_________+____#',
            '##ww##DD####ww##',
          ],
        },
        ground_stair: {
          rows: [
            '##ww##BB####ww##',
            '#_________+____#',
            '#_________+____w',
            '#55_______+____w',
            '#44_______d____#',
            '#33_______d____#',
            '#22_______+____#',
            '#11_______+____#',
            '#oo_______+____w',
            '#_________+____w',
            '#_________+____#',
            '##ww##DD####ww##',
          ],
        },
        upper: {
          rows: [
            'HHWWHHHHWWHHWWHH',
            'H_________+____H',
            'H_________+____W',
            'H_________+____W',
            'H__+______d____H',
            'H__+______d____H',
            'H__+______+____H',
            'H__+______+____H',
            'H__+______+____W',
            'H_________+____W',
            'H_________+____H',
            'HHWWHHHHWWHHWWHH',
          ],
        },
      },
      layouts: {
        loft: {
          weight: 1,
          storeys: ['ground_loft'],
          roof: {
            pitched: {
              ridge_along: 'x',
              rise: 1,
              run: 1,
              overhang: 1,
              roof_role: 'roof',
              gable_role: 'gable',
              eave_role: 'outer',
              accessible: true,
              loft_windows: {
                west: {
                  end: 'low',
                  span: [4, 8],
                  dy: [2, 4],
                  role: 'window',
                  sill_role: 'sill',
                },
              },
            },
          },
        },
        two_storey: {
          weight: 1,
          storeys: ['ground_stair', 'upper'],
          roof: {
            pitched: {
              ridge_along: 'x',
              rise: 1,
              run: 1,
              overhang: 1,
              roof_role: 'roof',
              gable_role: 'gable',
              eave_role: 'outer',
              accessible: false,
              loft_windows: {},
            },
          },
        },
      },
      looks: {
        brick: {
          weight: 2,
          blocks: {
            outer: building('brick'),
            foot: building('brick'),
            inner: building('wood'),
            sill: building('wood'),
            floor: building('wood'),
            stair: building('wood'),
            slab: building('wall_stone'),
            foundation: building('soiled_stone'),
            roof: building('slate'),
            gable: building('brick'),
            window: structures('glass'),
            ladder: structures('ladder'),
            door: building('wood'),
          },
        },
        plaster: {
          weight: 2,
          blocks: {
            outer: building('plaster'),
            foot: building('soiled_plaster'),
            inner: building('wood'),
            sill: building('wood'),
            floor: building('wood'),
            stair: building('wood'),
            slab: building('wall_stone'),
            foundation: building('soiled_stone'),
            roof: building('slate'),
            gable: building('boards'),
            window: structures('glass'),
            ladder: structures('ladder'),
            door: building('wood'),
          },
        },
        timber: {
          weight: 1,
          blocks: {
            outer: building('wood'),
            foot: building('wood'),
            inner: building('wood'),
            sill: building('wood'),
            floor: building('wood'),
            stair: building('wood'),
            slab: building('wall_stone'),
            foundation: building('soiled_stone'),
            roof: building('slate'),
            gable: building('wood'),
            window: structures('glass'),
            ladder: structures('ladder'),
            door: building('wood'),
          },
        },
      },
    },

    // 3. BARN (10 m x 8 m, double-height open hall + east wood hay loft, pitched roof, timber).
    // Horde in: floods straight through twin 3 m open gates, or breaks any wood wall/loft floor.
    // Player out: either opposite 3 m gate, or up east ladder to hay loft and breaking out through the east gable window beside the hatch (glass + wood sill). West gable window overlooks the empty hall (daylight only, no way out).
    'mork.deadvox:barn': {
      width: 20,
      depth: 16,
      storey_height: 6,
      allow_mirror: true,
      front: 'pz',
      slab: { depth: 1, role: 'slab' },
      foundation: { max_depth: 8, role: 'foundation' },
      stretches: {},
      letters: {
        '#': GROUND_WALL,
        '.': OPEN_VOID,
        '_': FLOOR_CELL,
        'o': OPEN_VOID,
        'w': GROUND_WINDOW,
        'G': { gate: { height: 6, above: [] } },
        'L': ladder('px'),
      },
      storeys: {
        ground: {
          rows: [
            '####GGGGGG####ww####',
            '#..........._______#',
            '#..........._______w',
            '#..........._______w',
            'w..........._______#',
            'w..........._______#',
            '#..........._______#',
            '#..........._____oL#',
            '#..........._____oL#',
            '#..........._______#',
            'w..........._______#',
            'w..........._______#',
            '#..........._______w',
            '#..........._______w',
            '#..........._______#',
            '####GGGGGG####ww####',
          ],
        },
      },
      layouts: {
        loft: {
          weight: 1,
          storeys: ['ground'],
          roof: {
            pitched: {
              ridge_along: 'x',
              rise: 1,
              run: 1,
              overhang: 1,
              roof_role: 'roof',
              gable_role: 'gable',
              eave_role: 'outer',
              accessible: true,
              loft_windows: {
                west: {
                  end: 'low',
                  span: [6, 10],
                  dy: [2, 4],
                  role: 'window',
                  sill_role: 'sill',
                },
                east: {
                  end: 'high',
                  span: [10, 12],
                  dy: [2, 4],
                  role: 'window',
                  sill_role: 'sill',
                },
              },
            },
          },
        },
      },
      looks: {
        timber: {
          weight: 1,
          blocks: {
            outer: building('wood'),
            foot: building('wood'),
            sill: building('wood'),
            floor: building('wood'),
            slab: building('wall_stone'),
            foundation: building('soiled_stone'),
            roof: building('slate'),
            gable: building('wood'),
            window: structures('glass'),
            ladder: structures('ladder'),
          },
        },
      },
    },

    // 4. SHOP (10 m x 8 m, glazed front, sight-broken back room, flat roof + parapet + bulkhead).
    // First playable version: front/back doorways stand open (doors are in slice/doors); wide glazed shopfront sits over breakable wood sill;
    //   horde can chew up through the wood flat roof deck from beneath.
    // Player out: front doorway, sight-broken back room to offset rear doorway, or ladder through bulkhead onto flat roof.
    'mork.deadvox:shop': {
      width: 20,
      depth: 16,
      storey_height: 6,
      allow_mirror: true,
      front: 'pz',
      slab: { depth: 1, role: 'slab' },
      foundation: { max_depth: 8, role: 'foundation' },
      stretches: {},
      letters: {
        '#': GROUND_WALL,
        'H': OUTER_WALL,
        '+': INNER_WALL,
        '_': FLOOR_CELL,
        'o': OPEN_VOID,
        'w': GROUND_WINDOW,
        'D': door('nz', 'nx', EXT_LINTEL),
        'B': door('pz', 'px', EXT_LINTEL),
        'd': door('nx', 'pz', INT_LINTEL),
        'R': door('nx', 'pz', EXT_LINTEL),
        'L': ladder('px'),
      },
      storeys: {
        ground: {
          rows: [
            '##BB####ww##########',
            '#___________+______#',
            'w___________d____oL#',
            'w___________d____oL#',
            '#___________+______#',
            '#___________+______#',
            '#++++++++++++______#',
            '#__________________#',
            '#__________________#',
            '#__________________#',
            'w__________________w',
            'w__________________w',
            '#__________________#',
            '#__________________#',
            '#__________________#',
            '##wwww##DD##wwwwww##',
          ],
        },
        bulkhead: {
          rows: [
            'HHHHHH',
            'H____H',
            'R____H',
            'R____H',
            'H____H',
            'HHHHHH',
          ],
        },
      },
      layouts: {
        single: {
          weight: 1,
          storeys: ['ground'],
          roof: {
            flat: {
              parapet_height: 2,
              parapet_role: 'outer',
              bulkhead: { x: 14, z: 0, storey: 'bulkhead' },
            },
          },
        },
      },
      looks: {
        brick: {
          weight: 2,
          blocks: {
            outer: building('brick'),
            foot: building('brick'),
            inner: building('wood'),
            sill: building('wood'),
            floor: building('wood'),
            slab: building('wall_stone'),
            foundation: building('soiled_stone'),
            window: structures('glass'),
            ladder: structures('ladder'),
            door: building('wood'),
          },
        },
        concrete: {
          weight: 1,
          blocks: {
            outer: manufactured('concrete'),
            foot: manufactured('concrete'),
            inner: building('wood'),
            sill: building('wood'),
            floor: building('wood'),
            slab: building('wall_stone'),
            foundation: building('soiled_stone'),
            window: structures('glass'),
            ladder: structures('ladder'),
            door: building('wood'),
          },
        },
      },
    },

    // 5. BLOCK (12 m x 10 m, 3..5 storeys, 4 rooms/floor, switchback core stairs to last inhabited floor + roof ladder & bulkhead).
    // First playable version: doorways stand open (doors are in slice/doors); ground windows sit over breakable wood sill;
    //   horde climbs concrete stairs to every inhabited storey, smashes wood room walls, and chews the wood flat roof deck beneath the roof.
    // Player out: opposite front/back lobby doorways, breaking out through room windows (glass + wood sill), or switchback stairs and roof ladder through bulkhead onto flat roof.
    'mork.deadvox:block': {
      width: 24,
      depth: 20,
      storey_height: 6,
      allow_mirror: true,
      front: 'pz',
      slab: { depth: 1, role: 'slab' },
      foundation: { max_depth: 8, role: 'foundation' },
      stretches: {},
      letters: {
        '#': GROUND_WALL,
        'H': OUTER_WALL,
        '+': INNER_WALL,
        '=': col(band(0, 5, 'inner'), band(5, 6, 'roof_deck')),
        '_': FLOOR_CELL,
        ',': col(band(5, 6, 'roof_deck')),
        'o': OPEN_VOID,
        'w': GROUND_WINDOW,
        'W': WINDOW,
        'D': door('nz', 'px', EXT_LINTEL),
        'B': door('pz', 'px', EXT_LINTEL),
        'p': door('nx', 'nz', INT_LINTEL),
        'q': door('nx', 'pz', INT_LINTEL),
        'r': door('px', 'nz', INT_LINTEL),
        's': door('px', 'pz', INT_LINTEL),
        'P': door('nx', 'nz', DECK_LINTEL),
        'Q': door('nx', 'pz', DECK_LINTEL),
        'T': door('px', 'nz', DECK_LINTEL),
        'U': door('px', 'pz', DECK_LINTEL),
        'K': door('pz', 'px', EXT_LINTEL),
        '1': stair(1, 'nz'),
        '2': stair(2, 'nz'),
        '3': stair(3, 'nz'),
        '4': stair(4, 'nz'),
        '5': stair(5, 'nz'),
        'a': stair(1, 'pz'),
        'b': stair(2, 'pz'),
        'c': stair(3, 'pz'),
        'd': stair(4, 'pz'),
        'e': stair(5, 'pz'),
        'N': ladder('nz'),
      },
      storeys: {
        ground_east_stair: {
          rows: [
            '####ww####BB######ww####',
            '#_______+______+_______#',
            '#_______+______+_______#',
            '#_______+______+_______#',
            'w_______p______r_______w',
            'w_______p______r_______w',
            '#_______+______+_______#',
            '#_______+______+_______#',
            '#_______+____55+_______#',
            '#_______+____44+_______#',
            '#++++++++____33++++++++#',
            '#_______+____22+_______#',
            '#_______+____11+_______#',
            '#_______+____oo+_______#',
            'w_______q______s_______w',
            'w_______q______s_______w',
            '#_______+______+_______#',
            '#_______+______+_______#',
            '#_______+______+_______#',
            '####ww####DD######ww####',
          ],
        },
        upper_west_stair: {
          rows: [
            'HHHHWWHHHHHHHHHHHHWWHHHH',
            'H_______+______+_______H',
            'H_______+______+_______H',
            'H_______+______+_______H',
            'W_______p______r_______W',
            'W_______p______r_______W',
            'H_______+oo____+_______H',
            'H_______+aa____+_______H',
            'H_______+bb____+_______H',
            'H_______+cc____+_______H',
            'H++++++++dd____++++++++H',
            'H_______+ee____+_______H',
            'H_______+______+_______H',
            'H_______+______+_______H',
            'W_______q______s_______W',
            'W_______q______s_______W',
            'H_______+______+_______H',
            'H_______+______+_______H',
            'H_______+______+_______H',
            'HHHHWWHHHHHHHHHHHHWWHHHH',
          ],
        },
        upper_east_stair: {
          rows: [
            'HHHHWWHHHHHHHHHHHHWWHHHH',
            'H_______+______+_______H',
            'H_______+______+_______H',
            'H_______+______+_______H',
            'W_______p______r_______W',
            'W_______p______r_______W',
            'H_______+______+_______H',
            'H_______+______+_______H',
            'H_______+____55+_______H',
            'H_______+____44+_______H',
            'H++++++++____33++++++++H',
            'H_______+____22+_______H',
            'H_______+____11+_______H',
            'H_______+____oo+_______H',
            'W_______q______s_______W',
            'W_______q______s_______W',
            'H_______+______+_______H',
            'H_______+______+_______H',
            'H_______+______+_______H',
            'HHHHWWHHHHHHHHHHHHWWHHHH',
          ],
        },
        top_north_ladder: {
          rows: [
            'HHHHWWHHHHHHHHHHHHWWHHHH',
            'H,,,,,,,=,,NN,,=,,,,,,,H',
            'H,,,,,,,=,,oo,,=,,,,,,,H',
            'H,,,,,,,=,,,,,,=,,,,,,,H',
            'W,,,,,,,P,,,,,,T,,,,,,,W',
            'W,,,,,,,P,,,,,,T,,,,,,,W',
            'H,,,,,,,=,,,,,,=,,,,,,,H',
            'H,,,,,,,=,,,,,,=,,,,,,,H',
            'H,,,,,,,=,,,,,,=,,,,,,,H',
            'H,,,,,,,=,,,,,,=,,,,,,,H',
            'H========,,,,,,========H',
            'H,,,,,,,=,,,,,,=,,,,,,,H',
            'H,,,,,,,=,,,,,,=,,,,,,,H',
            'H,,,,,,,=,,,,,,=,,,,,,,H',
            'W,,,,,,,Q,,,,,,U,,,,,,,W',
            'W,,,,,,,Q,,,,,,U,,,,,,,W',
            'H,,,,,,,=,,,,,,=,,,,,,,H',
            'H,,,,,,,=,,,,,,=,,,,,,,H',
            'H,,,,,,,=,,,,,,=,,,,,,,H',
            'HHHHWWHHHHHHHHHHHHWWHHHH',
          ],
        },
        bulkhead: {
          rows: [
            'HHHHHHHH',
            'H,,,,,,H',
            'H,,,,,,H',
            'H,,,,,,H',
            'H,,,,,,H',
            'HHKKHHHH',
          ],
        },
      },
      layouts: {
        three: {
          weight: 2,
          storeys: ['ground_east_stair', 'upper_west_stair', 'top_north_ladder'],
          roof: {
            flat: {
              parapet_height: 2,
              parapet_role: 'outer',
              bulkhead: { x: 8, z: 0, storey: 'bulkhead' },
            },
          },
        },
        four: {
          weight: 2,
          storeys: [
            'ground_east_stair',
            'upper_west_stair',
            'upper_east_stair',
            'top_north_ladder',
          ],
          roof: {
            flat: {
              parapet_height: 2,
              parapet_role: 'outer',
              bulkhead: { x: 8, z: 0, storey: 'bulkhead' },
            },
          },
        },
        five: {
          weight: 1,
          storeys: [
            'ground_east_stair',
            'upper_west_stair',
            'upper_east_stair',
            'upper_west_stair',
            'top_north_ladder',
          ],
          roof: {
            flat: {
              parapet_height: 2,
              parapet_role: 'outer',
              bulkhead: { x: 8, z: 0, storey: 'bulkhead' },
            },
          },
        },
      },
      looks: {
        concrete: {
          weight: 2,
          blocks: {
            outer: manufactured('concrete'),
            foot: manufactured('concrete'),
            inner: building('wood'),
            sill: building('wood'),
            floor: manufactured('concrete'),
            roof_deck: building('wood'),
            stair: manufactured('concrete'),
            slab: building('wall_stone'),
            foundation: building('soiled_stone'),
            window: structures('glass'),
            ladder: structures('ladder'),
            door: building('wood'),
          },
        },
        brick: {
          weight: 1,
          blocks: {
            outer: building('brick'),
            foot: building('brick'),
            inner: building('wood'),
            sill: building('wood'),
            floor: manufactured('concrete'),
            roof_deck: building('wood'),
            stair: manufactured('concrete'),
            slab: building('wall_stone'),
            foundation: building('soiled_stone'),
            window: structures('glass'),
            ladder: structures('ladder'),
            door: building('wood'),
          },
        },
      },
    },
  },
};

export default buildings;
