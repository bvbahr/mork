// `new-ground` with the places of `places.ts` written out beside it, for the test that holds them against the map: it
// reads them where every test reads content, so that it needs no evaluator where it runs.
import newGround from './new-ground.ts';
import places from './places.ts';

export default { ...newGround, 'places.json': places };
