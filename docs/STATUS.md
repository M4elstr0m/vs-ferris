# Status

Last updated: 2026-12-22.

## Verified

- Translator: 120 native-versus-translated comparisons match.
- On a real 1.22.7 dedicated server (`just smoke`): chat commands, tick listeners and unregistering, callbacks, entity spawn events, block read and write, block behaviors, entity spawn, health, damage, attributes, death, entity behaviors, item spawn, config, save data, panic recovery, and `examples/sting` loading without errors.
- Linux only.

## Not verified (needs a person in the game)

- **The mod on a client at all**: single player start-up, or a client joining.
- Sting itself: the variant swap, the blue light, the tooltip.
- Everything about players: messages, held item, giving items, privileges.
- Player events (join, chat, death, break and place).
- Collectible behavior hooks.
- Network message delivery.
- Windows and macOS.

First thing to do: `just install examples/sting`, create a creative world, run `/giveitem sting:sting-dull`, hold it, and spawn a drifter nearby.

## Not yet in the API

Roughly in the order the author's plans will need them:

1. Player attributes, stats, classes and inventory beyond the active slot.
2. Item attributes and durability.
3. Client side: HUD and dialogs, hotkeys, particles, sounds, point lights.
4. Entity AI, spawning rules, dialogue and traders (quests and NPCs).
5. Custom item, block and entity classes (today: behaviors only).
6. Block entities.
7. Harmony-style patching of game methods (localized health will likely need it).
8. World generation (runs on other threads; needs its own design).
9. Rendering and shaders.

## Known limits

- Each call into the game allocates on both sides; no bulk operations yet.
- A mod built with `vsferris new` points at this checkout by path.
- No licence chosen (ADR 0004).
