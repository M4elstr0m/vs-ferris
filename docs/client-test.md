# Testing in the real client

What only a person at the game can judge. It takes about ten minutes, in two parts. Close the game between them.

On a laptop with two graphics cards, start each command that opens the game with `prime-run`.

## Part 1: one world, everything on screen

```bash
prime-run just client-check
```

It builds four mods (the client check, pincer, the bug tracker and the graphics check), then opens the creative world `vsferris-check`. Sign in first if the game asks.

| # | Do | Expect |
|---|---|---|
| 1 | Wait about ten seconds in the world | Chat says `CLIENTCHECK done: N of N worked`, and `ENGINECHECK done: 3 of 3 worked` |
| 2 | Look at the panel "Client check", then press `K` | The text is readable, and `K` closes it |
| 3 | The panel "Screen with a key" is open: press `L` twice | It closes and opens again, and reads "Redrawn" before the first press |
| 4 | Press `O`, look, then press `Esc` | White particles rise around you, and a sign editor titled "Client check: dialog over a block" opens. If nothing happens, check which key "Client check: particles and a block dialog" has in the controls settings |
| 5 | Type `/giveitem pincer:pincer-dull 1` and hold the Pincer | It is in your hand with no glow. Its tooltip says "A blade shaped after a crab's claw" |
| 6 | Type `/giveitem game:creature-drifter-normal 1`, then right click the ground with it, a few blocks away | Within a second the Pincer turns rust orange and lights up its surroundings (easiest to see in the dark: `/time set night`). The tooltip says "It glows rust orange" |
| 7 | Type `/giveitem game:blade-falx-iron 1` and kill the drifter with it | With the Pincer back in your hand, the glow is gone |
| 8 | Press `J` | "Bug tracker" opens with "Bugs squashed: 1" or more, and Close closes it |
| 9 | Press `Esc`, open the controls settings | The keys are listed by name, such as "Open the bug tracker", not as `bugtracker:hotkey` |

Then quit the game.

## Part 2: joining a server

In one terminal, start a server on the client check. It listens on this computer only:

```bash
cargo run -p vsferris-cli -- serve examples/clientcheck
```

In another, start the game on the same mod, without a world:

```bash
prime-run cargo run -p vsferris-cli -- play examples/clientcheck
```

When the server is running, type this into its terminal, or it lets nobody in:

```
/serverconfig whitelistmode off
```

In the game: Multiplayer, Add new server, address `127.0.0.1:42421`, then join it.

Expect `CLIENTCHECK done: N of N worked` in chat again. This time the client and the server are two programs, so the messages between them cross the network. Quit the game, then type `/stop` in the server's terminal.

## If something fails

Note the number of the step and what you saw. The lines starting `CLIENTCHECK` and `ENGINECHECK` in `client-main.log`, in the game's `Logs` folder, say which check failed and why.
