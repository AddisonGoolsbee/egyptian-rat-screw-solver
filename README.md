# ers-engine

Egyptian Rat Screw (slaps) in Rust, with bots that have reaction times, and the math for when to slap a card before you've seen it.

### Rules

- J, Q, K, A give the next player 1, 2, 3, 4 chances to answer with a face card. Miss and whoever laid it takes the pile.
- Slap a double (4 4) or a sandwich (4 9 4). First hand down takes the pile, even on a last chance.
- A wrong slap burns 1 card under the pile (`--burn 2` for two). Burned cards never count toward a slap.
- Out of cards, you can still slap back in, but one wrong slap locks you out until the pile is taken.
- If everyone runs out with no face card showing, whoever laid the last card takes the pile.

The engine takes 2 to 26 players. The bots and math are for 2.

### When to slap blind

Blind means your hand comes down with the card, before you know what it is. You win the race almost every time but burn a card when it's wrong, which is 88% of the time.

Count points in the pile: J 6, Q 3, K 2, A 2, numbers 0. Slap the next card blind at:

| chances left | your face card, they flip | their face card, you flip |
|---|---|---|
| 1 (J, or the last chance on anything) | 4+, so always on a fresh J | 10+ |
| 2 (Q) | 4+ | 9+ |
| 3 (K) | 6+ | 7+ |
| 4 (A) | 7+ | 6+ |

The face card itself counts. No face card out means no points, so don't.

Roughly, for a card that was just laid:

- your J: always
- your Q: if there's any other face card under it
- your K or A: if there's a J in there, or a few other face cards
- their J: only on a big pile, like J J or J Q K
- their Q, K or A: basically only if there's a J in the pile

This is for players with equal reactions. 50 ms slower, need 1 to 4 points less. 50 ms faster, need a lot more (21 on their J). Two card burns roughly double everything. `table --faster N` and `--burn 2` print exact numbers.

### When to slap on a picture

You can see that a card is a J, Q or K before you can tell which. Slower than blind, faster than a real reaction (300 ms vs 400 here, `--ms` changes it). It wins the race against a reaction 90% of the time.

It can only work if there's a J, Q or K in the top two cards. Then a picture is a slap 27% of the time (3 of 11), or 60% with two different ones on top (6 of 10). Blind is 12%.

### The table

Against someone who only reacts. Auto is blind, 5+ is points in the pile with the top cards counted.

You placed it, they flip:

| | 1st flip | 2nd | 3rd | 4th |
|---|---|---|---|---|
| J | auto | | | |
| Q | react, auto at 5+ | auto | | |
| K | react | react, auto at 7+ | react, auto at 5+ | |
| A | react | react, auto at 7+ | react, auto at 7+ | react, auto at 5+ |

If it's on top of a different face card, the 1st flip changes: J on anything and Q on A are auto, everything else is picture.

With 3 cards or fewer in your hand, don't auto on your Q, K or A.

They placed it, you flip: picture if there's a J, Q or K in the top two, otherwise react. Never auto.

This wins 86.2% against `react` at equal speed (`table`). `rows` swaps one row at a time and shows what each is worth. The solver's own thresholds have more switches in them (auto at 19+ on their J and so on) and do worse, 85.2%. It ignores hand size and what's already been used up, so it autos a bit too early.

You flipping is the good case for pictures. If a picture lands and it isn't a slap, you just answered them, so the pile is probably yours and so is your burned card. When they flip, a picture means they just answered you.

Against someone who slaps blind well, picture slaps are close to useless, their hand is already down. This table only gets 39.9% against `ev`. Go back to the blind table. `pictures` prints both cases for every spot.

| | vs react | vs ev |
|---|---|---|
| ev (blind or react) | 75.5 | 50 |
| picture (picture or react) | 81.1 | 27.8 |
| table (above) | 86.2 | 39.9 |
| snaprule (older short version) | 85.0 | 44.8 |
| snap (exact, expects a reactor) | 84.5 | 47.5 |
| nash (exact, expects someone as good) | 76.4 | 51.7 |

If you only see pictures 25 ms sooner, `snap` gets 76.8 against `react`. At 50 ms it's 80.2, at 150 ms 86.7.

### The math

Slap blind when

```
edge * (hit * pile + landing) > lost * burn
```

- `hit`, chance the next card is a slap. Two ranks work, 3 left of each, 50 unseen cards: 6/50 = 12%.
- `edge`, how much more often blind wins the race than reacting. Equal players split reactions, so 100% - 50% = 0.5. It's still 0.5 if they slap blind too (50% - 0%), so between blind and reacting, at equal speed, the answer doesn't depend on what they do. Picture slaps below change that.
- `pile`, points in it now. `landing` is the points on the matching card times its chance.
- `lost`, chance it's wrong and they end up with the pile. If you win the pile you get your burned card back, so a miss is only as expensive as the pile is likely to go to them.
- `burn`, an average card is worth 1 point.

`lost` is why whose jack it is matters so much. The player who laid a jack wins the pile about 80% of the time (Q 66%, K 54%, A 47%). After a wrong blind slap on your own jack the burned card is gone 16% of the time, on theirs 84%:

```
your J    0.88 * 0.162 / (0.5 * 0.12) - 3 = -0.6    any pile
their J   0.88 * 0.838 / (0.5 * 0.12) - 3 =  9.3    J plus 4 more
```

(the 3 is the average landing card, half jack and half number)

`odds.rs` gets `lost` by solving every (top card, card under it, chances left, who flips) spot at once. `check` compares it with real games. They agree within about half a point per spot.

### Points

First version counted cards and it was wrong. `values` fits win rate on what's in your hand when a pile starts:

| holding one more | win % | in average cards |
|---|---|---|
| J | +12.2 | 6.2 |
| Q | +6.3 | 3.2 |
| K | +4.3 | 2.2 |
| A | +3.7 | 1.9 |
| 2 to 10 | -0.1 | 0.0 |

Round to 6, 3, 2, 2, 0 and a deck is 52 points. K is a bit better than A, about 2.2 to 1.9: an ace gives them 4 chances to answer, a king 3. Refit on games between the smart bots, the numbers barely move.

### Bots

Row's win % against column, both reacting in 400 ms, 400k games each (+- 0.15):

| | react | always | cards | flat8 | rule | ev | count | memory |
|---|---|---|---|---|---|---|---|---|
| react | 50.0 | 67.8 | 33.3 | 29.3 | 25.0 | 24.5 | 24.5 | 3.6 |
| always | 32.2 | 50.2 | 28.5 | 24.9 | 22.0 | 24.2 | 24.1 | 10.1 |
| cards | 66.5 | 71.6 | 50.1 | 48.0 | 43.7 | 42.8 | 42.8 | 10.1 |
| flat8 | 70.4 | 75.4 | 52.0 | 50.0 | 45.2 | 44.0 | 43.9 | 8.6 |
| rule | 75.1 | 78.0 | 56.6 | 54.8 | 50.0 | 48.6 | 48.4 | 11.5 |
| ev | 75.5 | 75.9 | 57.3 | 56.1 | 51.3 | 49.9 | 49.9 | 13.1 |
| count | 75.5 | 76.0 | 57.3 | 56.1 | 51.4 | 50.0 | 50.1 | 13.2 |
| memory | 96.4 | 89.9 | 89.9 | 91.4 | 88.4 | 86.8 | 86.7 | 50.1 |

- `react` only slaps what it sees, `always` slaps every card blind
- `rule` is the table above, `flat8` slaps at 8 points no matter what
- `ev` is the exact formula, `cards` is the same but counts cards instead of points
- `count` also counts ranks in the pile. Not worth doing
- `memory` remembers the order of every card it has seen. Not human

Reaction time is a normal plus an exponential tail. Against `react` at 400 ms:

| your speed | just reacting | with `ev` |
|---|---|---|
| 350 ms | 94.4 | 92.0 |
| 380 ms | 77.5 | 82.6 |
| 400 ms | 50.0 | 75.5 |
| 420 ms | 22.5 | 70.0 |
| 450 ms | 5.6 | 63.8 |
| 500 ms | 1.2 | 59.6 |

If you're clearly faster, just react.

### No neural net

There's one choice per card (wait, picture, blind) and a formula for it. `sweep` makes the bot greedier or more careful than the formula says, and against itself nothing gains more than about 0.1 points. What beats it is memory, and that's bookkeeping.

### Use it

```
cargo build --release
alias ers=target/release/ers-engine

ers pictures --ms 350       # you see pictures 50 ms sooner than full cards
ers table --faster=-50      # thresholds if you're 50 ms slower
ers duel ev react --ms-a 450 --ms-b 400
ers matrix
ers sweep
ers check
ers values
ers rows --theirs           # what each row of the table is worth
ers watch ev react          # read one game
```

### Shortcuts taken

- Blind slaps always land just after the card. No slapping too early.
- Reactors never slap wrong and never miss a real one.
- Pictures and blind slaps are never mistimed or misread. An ace never looks like a picture.
- `ev` assumes the other player reacts. At equal speed that changes nothing, at unequal speeds a mind game is possible and isn't solved here.
- The solver ignores hand sizes and treats the deck as 50 unseen cards every time.
