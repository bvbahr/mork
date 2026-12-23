import { keyed } from '../lib/pack.ts';
import { ids } from '../packs.ts';

// The base language. Each {} takes the next display value supplied by the screen.
const knownServer = 'Known server';

export default keyed(ids.ui, {
  protocol_digest:
    "This server speaks another network protocol than your game does. Update the game, or ask the server's host to.",
  worldgen_version:
    'This server builds its terrain with another version of the world generator than your game does, so you would not see the same world.',
  server_full:
    "This server has no place left for another player. Try again later, or ask the server's host for more places.",
  asset_pack_missing:
    "This server's creatures are drawn with art your game lacks, or has in another version. Install your game's art again, or ask the server's host which version it uses.",
  content_unusable:
    "Your game cannot run this server's content: your game's own settings name something it lacks, or it needs more memory than your game gives it. Ask the server's host which content it runs.",
  content_mismatch:
    "This server sent other game content than it announced. Try again, or tell the server's host.",
  too_many_actors:
    "This server has more creatures and players than your game can show at once, so you would meet some you cannot see. Ask the server's host to lower its actor count, or play on another server.",
  no_view_distance_fits:
    "Your computer cannot show this server's world, not even at the shortest view distance, or the server lets you see too short a way. Free some memory and try again, or ask the server's host how far it lets players see.",

  key_unreadable:
    "Your key, which is who you are to every server, cannot be used: the game could not read it, or make one, in your folder. The game's output says which file, and why.",
  key_malformed:
    "Your key file holds no key this game can read, so it may be damaged. The game's output says which file. Restore it from a copy; if you move it away, the game makes a new key, and every server meets a new player.",
  key_exposed:
    "Other users of this computer can read your key, which is who you are to every server, so it may have been copied and the game will not use it. The game's output says which file, and the command that makes it yours alone.",
  player_folder_not_private:
    "The game cannot keep your key private in your folder: its filesystem lets other users read any file made there, so the game made no key. Move your folder to a filesystem that keeps files private to their owner.",
  gpu_unfit:
    "This computer's graphics cannot draw the game's world. Update the graphics driver, then start the game again; the game's output says what is missing.",
  no_memory:
    'The game could not set aside the memory it needs. Close other programs, then start the game again.',
  config_error:
    "The game's content asks for more than the game can run. Use the content that came with the game.",
  core_not_started:
    "The game's engine did not start. Start the game again; if it fails again, the game's output says why.",
  start_cache_unusable:
    "The game could not use its cache folder, where it keeps the content it plays. Make room or give the game the folder; the game's output says which folder, and why.",

  view_title: 'View distance',
  view_server: 'This server lets you see less far than your game asks for: {} m across the ground, {} m up and down.',
  view_memory: 'To fit your memory, you see less far than you asked for: {} m across the ground, {} m up and down.',
  view_gpu: 'To fit your graphics card, you see less far than you asked for: {} m across the ground, {} m up and down.',

  joining: 'Joining a server',
  connecting: 'Connecting to {}',
  declined: 'Turned away by {}',
  failed: 'The connection to the server ended.',
  retry: 'Try again',
  quit: 'Quit',
  new_server: 'You have not played on this server before. It proves who it is with this key:',
  trust_advice: 'Trust it if this is the key its operator gave you. Once you do, the game refuses this address if its key ever changes.',
  trust: 'Trust and join',
  leave: 'Leave',
  changed: "This server's key is not the one you trusted at its address. Another server may be posing as it, so the game did not join it.",
  offered: 'Offered: {}',
  trusted: 'Trusted: {}',
  known_server: knownServer,
  changed_advice: `If its operator told you the key changed, forget the key you trusted under ${knownServer}. The game then asks you about the new key, unless the program that started the game vouches for it.`,
  untrusted: "You did not trust this server's key, so the game did not join it.",
  trusting: 'You trust this key at this address:',
  forget_advice: "Forget it only on its operator's word that the server's key changed. The next time you join, the game asks whether you trust the key the server offers, as it did the first time, unless the program that started the game vouches for that key.",
  forget: 'Forget this server',
  back: 'Back',
  forgetting: 'Forgetting the key you trusted at this address.',
  forgotten: 'The key you trusted at this address is forgotten. When you try again, the game asks whether you trust the key the server offers, unless the program that started the game vouches for it. Trust it only if it is the key its operator gave you.',
  known_servers_unusable: 'The game could not read or write the file of the servers you trust, so it cannot tell this server from one posing as it.',
  known_servers_advice: 'Repair the file, or remove it to trust each server afresh, then try again:',
  cache_unusable: "The game could not use its cache folder to keep this server's content. Its output says which folder or file, and why; free some space or fix its permissions, then try again.",
  replaced:
    'You joined this server again from another copy of the game, which now plays your character. This copy was disconnected.',
  other_content:
    "The content your game loaded is not the content this server announced, so the game could not begin the session. Start the game again and join afresh; if it happens again, tell the server's host.",
  not_started: 'The game did not start',
  player_folder: 'Your folder, which keeps your key and the servers you trust:',
  start_result: "The engine's code for it: {}",
  tool_label: '[{}] {}',
  view_settings: 'View',
  view_distance: 'View distance',
  view_coarse: 'Coarser steps from',
  view_fog: 'Fog from',
  view_offer: '{} x {} m',
  view_offer_rejoin: '{} x {} m *',
  coarse_offer: '{} / {} m',
  fog_offer: '{} m',
  view_denied_server: '{} x {} m: the server does not see that far.',
  view_denied_memory: '{} x {} m: not enough memory.',
  view_denied_gpu: '{} x {} m: your graphics card cannot hold it.',
  view_rejoin_mark: '* Choosing it rejoins the server when you close this.',
  view_rejoin_owed: 'Closing this rejoins the server.',
  rejoining: 'Rejoining at the new view distance.',
  settings_unread: 'Your view settings could not be read, so the defaults are used: {}',
  settings_unwritten: 'Your view settings could not be kept: {}',
  devtools: 'Devtools',
  flight: 'Flight',
  noclip: 'Noclip',
  not_granted: 'This server does not grant it to you.',
  kind_cannot: 'Your kind cannot move so.',
});
