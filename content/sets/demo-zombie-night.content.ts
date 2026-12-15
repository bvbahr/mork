// The zombie demo begun at night, for judging the hunt in the dark without waiting out a day: a
// fresh world starts just after nightfall, so a player joins into darkness with the zombie near.
import { change } from '../lib/overlay.ts';
import demoZombie from './demo-zombie.content.ts';

export default change(demoZombie, {
  'time.json': { day: { start_hour: 21 } },
});
