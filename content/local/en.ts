// The base language. A prefix includes its space before the value the screen appends.
const knownServer = 'Known server';

export default {
  'mork.ui:protocol_digest':
    "This server speaks another network protocol than your game does. Update the game, or ask the server's host to.",
  'mork.ui:worldgen_version':
    'This server builds its terrain with another version of the world generator than your game does, so you would not see the same world.',
  'mork.ui:server_full':
    "This server has no place left for another player. Try again later, or ask the server's host for more places.",
  'mork.ui:asset_pack_missing':
    "This server's creatures are drawn with art your game lacks, or has in another version. Install your game's art again, or ask the server's host which version it uses.",
  'mork.ui:content_unusable':
    "Your game cannot run this server's content: your game's own settings name something it lacks, or it needs more memory than your game gives it. Ask the server's host which content it runs.",
  'mork.ui:content_mismatch':
    "This server sent other game content than it announced. Try again, or tell the server's host.",

  'mork.ui:key_unusable':
    "Your key, which is who you are to every server, cannot be used: the game could not read or make it in your folder, or others than you may read it. The game's output says which, and how to mend it.",
  'mork.ui:no_memory':
    'The game could not set aside the memory it needs. Close other programs, then start the game again.',
  'mork.ui:config_error':
    "The game's content asks for more than the game can run. Use the content that came with the game.",
  'mork.ui:core_not_started':
    "The game's engine did not start. Start the game again; if it fails again, the game's output says why.",
  'mork.ui:start_cache_unusable':
    "The game could not use its cache folder, where it keeps the content it plays. Make room or give the game the folder; the game's output says which folder, and why.",

  'mork.ui:joining': 'Joining a server',
  'mork.ui:connecting': 'Connecting to ',
  'mork.ui:declined': 'Turned away by ',
  'mork.ui:failed': 'The connection to the server ended.',
  'mork.ui:retry': 'Try again',
  'mork.ui:quit': 'Quit',
  'mork.ui:new_server': 'You have not played on this server before. It proves who it is with this key:',
  'mork.ui:trust_advice': 'Trust it if this is the key its operator gave you. Once you do, the game refuses this address if its key ever changes.',
  'mork.ui:trust': 'Trust and join',
  'mork.ui:leave': 'Leave',
  'mork.ui:changed': "This server's key is not the one you trusted at its address. Another server may be posing as it, so the game did not join it.",
  'mork.ui:offered': 'Offered: ',
  'mork.ui:trusted': 'Trusted: ',
  'mork.ui:known_server': knownServer,
  'mork.ui:changed_advice': `If its operator told you the key changed, forget the key you trusted under ${knownServer}. The game then asks you about the new key.`,
  'mork.ui:untrusted': "You did not trust this server's key, so the game did not join it.",
  'mork.ui:trusting': 'You trust this key at this address:',
  'mork.ui:forget_advice': "Forget it only on its operator's word that the server's key changed. The next time you join, the game asks whether you trust the key the server offers, as it did the first time.",
  'mork.ui:forget': 'Forget this server',
  'mork.ui:back': 'Back',
  'mork.ui:forgetting': 'Forgetting the key you trusted at this address.',
  'mork.ui:forgotten': 'You trust no key at this address now. When you try again, the game asks whether you trust the key the server offers: trust it only if it is the key its operator gave you.',
  'mork.ui:known_servers_unusable': 'The game could not read or write the file of the servers you trust, so it cannot tell this server from one posing as it.',
  'mork.ui:known_servers_advice': 'Repair the file, or remove it to trust each server afresh, then try again:',
  'mork.ui:cache_unusable': "The game could not use its cache folder to keep this server's content. Its output says which folder or file, and why; free some space or fix its permissions, then try again.",
  'mork.ui:not_started': 'The game did not start',
  'mork.ui:player_folder': 'Your folder, which keeps your key and the servers you trust:',
  'mork.ui:start_result': "The engine's code for it: ",
  'mork.ui:devtools': 'Devtools',
  'mork.ui:flight': 'Flight',
  'mork.ui:not_granted': 'This server does not grant it to you.',
  'mork.ui:kind_cannot': 'Your kind cannot move so.',
};
