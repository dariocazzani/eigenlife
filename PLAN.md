# Eigenlife: the plan

Eigenlife is an engine for growing self-replicating programs. It starts from random bytes, lets programs rewrite each other, and shows when copying appears. The first goal is to reproduce [Computational Life](https://arxiv.org/abs/2406.19108) properly. The lasting goal is a small engine that other projects can build on.

Every step below ends with something you can use, and nothing that works today stops working along the way.

## The shape

| Part | Job |
|---|---|
| `eigenlife` | the engine, a library with no user interface |
| `eigenlife-cli` | the `eigenlife` command |
| `web` | one page, used both in the browser and on your own machine |

The engine has four places to plug something in:

- **Language:** what each byte does.
- **World:** who meets whom. So far you can only pick one that the paper uses.
- **Physics:** what limits a run and what goes wrong in it, such as step limits, mutation and noise.
- **Probes:** what gets measured.

It has to keep three promises, and a test holds it to each:

1. The same seed gives the same universe, on any machine and any number of threads.
2. With every extra switched off, runs match the original code byte for byte.
3. A probe never changes the run it measures.

## Step 1: solid ground

**You can use:** today's app under its new name, a demo whose controls work, and a README you can trust.

- [x] Commit the unfinished self-replicator check (`self-rep`).
- [x] Make the demo's settings work, and keep the page responsive once life takes over.
- [x] Fix the takeover detector, which also fired on lifeless soups, and correct the README.
- [x] Rerun the 24 soups and add how many came alive: 10, or 42%.
- [x] Rename the crates and the command.
- [x] Rename the GitHub repo, which moves the demo to its new address.
- [x] Delete leftovers: built web files, one-off scripts and a GitHub device ID.
- [x] Check the engine against the original code's soups before every merge. That used to be done by hand.

**Done when** switching to Grid in the demo starts a grid soup, and one wrong byte fails the build.

## Step 2: one engine

**You can use:** all 13 languages of the original code, in the terminal and in the demo, plus your own BFF-style language from a small text file.

- [x] Turn languages into data: a text file for each of the BFF family, with Forth and SUBLEQ behind the same interface.
- [x] Use one soup loop for both the mixed world and the grid.
- [x] Match the original code's grid. Its edges are walls, where ours wrapped around and used the same random numbers twice.
- [x] Check every language against the original's soups before every merge.
- [x] Add `--lang` to the command and a language picker to the demo.
- [x] Write a replicator for every language, to plant.

**Done when** 13 of 13 languages match byte for byte and the old engine is deleted.

## Step 3: the library

**You can use:** Eigenlife as a dependency, with your own rules in about 30 lines.

This comes before the paper's results because a project outside this repo is waiting for it, and because those results mostly take computer time.

- [x] Open up the meeting. Your own function decides how two programs run, and knows where they are and what they contain.
- [x] Let programs carry something of your own from one meeting to the next, such as an energy budget.
- [ ] Settle the interface once two real users have shaped it: that project, and the paper's results in step 4.
- [x] Write a short guide with four runnable examples, built before every merge so it can't go stale.
- [ ] Release version 0.3 with a changelog. The tags up to 0.2 are from before the rename and have no such library.

**Done when** a separate project runs its experiments without touching the engine.

## Step 4: the paper

**You can use:** one command per result, and a results page that fills up as runs finish.

| Result | What the paper reports |
|---|---|
| Life appears (Fig. 5) | 40% of soups within 16,000 epochs |
| Mutation (Fig. 6) | from 44% with none, up to 58% at 0.1%, down to 6% at 1% |
| Not a lucky start (Fig. 7) | 3 in 1,000 soups within 128 epochs |
| One planted replicator (Fig. 7) | takes over 22% of the time |
| No randomness after the start (Fig. 7) | about 50% come alive |
| Grid (Section 2.2) | replicators spread and compete for space |
| Forth (Section 3.1) | one-byte replicators first, then whole programs |
| SUBLEQ (Section 3.2) | nothing appears, but a planted replicator takes over |

- [ ] Teach `sweep` the three things it lacks: planting replicators, keeping the pairings fixed, and picking up where it stopped.
- [ ] Use 100 soups per setting where the paper used 1,000. That pins a rate down to about ±10 points and takes about 2 hours per setting on a laptop. More soups can be added later.
- [ ] Put every result on one page, next to the paper's number and the command that made it.

**Done when** every row has our number, its uncertainty and the command that made it. The Z80, the 8080 and single long tapes wait, because each needs a different engine.

## Step 5: the playground

**You can use:** a public page where anyone can grow life and share it with a link.

Started early, because the old apps were hard to use.

- [x] Replace the browser demo with a proper web page. The engine runs in the background, so the page stays smooth.
- [x] Pick a world, its size, its mutation rate and a seed. Zoom in to the code, and click any program to read it.
- [x] Plant a replicator, for when waiting thousands of epochs is no fun.
- [x] Give every run a link that recreates the same universe.
- [x] Pick a language.
- [ ] Step through a single meeting.
- [ ] Drive the full-speed engine from the same page on your own machine, and replay recorded runs.
- [x] Delete the native app. It was 1,113 lines next to an engine of 1,600, and the page does all it did except replaying recorded runs.

**Done when** someone who has never heard of the paper opens a link and sees life start within a minute.

## How we keep it maintainable

- The main branch always works. An old part goes only when its replacement does the same job.
- Changes are small, one thing each, and every step ends in a tagged version.
- Something enters the engine only if the paper needs it or two different projects do. Everything else plugs in from outside.
- Papers and experiments live in their own repos and pin a released version, so their results can still be rerun later.
- No number goes in the README without the command that made it.
- Decisions rest on things we can check: exact matches, who copies whom, who is still alive. No single score decides.

## Parked

Evolving instruction sets, GPU support, the Z80 and long tapes. Each one waits until a step above needs it or a project asks for it.
