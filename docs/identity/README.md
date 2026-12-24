# Identity reel

## v2 (current)

`v2/reel.svg` is the motion identity of what-ive-done: 9 scenes in 27.6 seconds, looping. It is
drawn in code (SVG and CSS, no video, no script), so GitHub plays it inline. `v2/reel.mp4` is the
same reel at 2560x1440 and 30 fps for sharing, and `v2/poster.png` is its closing frame. With
reduced motion turned on, the SVG shows the closing frame as a still.

Scenes:
1. Intro, the recorder boots: a red REC dot blinks beside a ticking timecode while a trace draws
   across the frame and spikes on hook events (`SessionStart`, `PreToolUse`, `PostToolUse`). The
   last spike lands on the centre line and the trace collapses into the `wid` mark.
2. Hooks: a split-flap board; the 15 default hook names flip into place row by row, each with an
   `ok` status, around the mark.
3. CLI: `wid init --local`, `wid sessions`, `wid stats`, `wid serve`, over faint falling glyphs
   (decoration only).
4. Activity band: one cell per tool call of the synthetic session, failures outlined, with its
   summary line.
5. Redaction: a token in a hook payload is struck, then the stored `[REDACTED:github-token]`
   decodes into place through scrambled glyphs.
6. Record latency: the 4.8 ms median rolls into place digit by digit; 5.5 ms p95 beneath.
7. Replay: two-line transcript rows lit by the playhead, a denied command in red.
8. Spec sheet: the stack, over giant cropped `what-ive-done` type sliding behind it.
9. Outro, rewind: the playhead runs backwards over a band of event cells, the timecode counts
   down from 8 minutes to zero, REC becomes a stopped square, a `SessionEnd` tag fires and the
   lockup is what is left.

Every figure in the reel comes from this repository: the hook list from `src/init.rs`, the
session summary from `web/src/summary.test.ts` (the synthetic session in
`scripts/synth_session.py`, which also provides the replayed calls and their result lines), the
latency from the README's Performance section, and the stack from
`Cargo.toml` and the README. The band's cell colors and heights are drawn to match the summary
(105 calls, 7 failed, mostly Bash), not read from a recording. The intro trace and the outro
cells are illustrative, with no numbers, and the outro timecode counts down from the 8 minutes of
that synthetic session. The hook names in the intro and the `SessionEnd` tag come from `src/init.rs`.

Effects (from the Collect UI motion round, all drawn in SVG and CSS): split-flap board, odometer,
decode, character rain and marquee type. Scrambled glyphs are decoration; every text and number
ends on the real string.

Type is Geist Mono (SIL Open Font License 1.1), converted to outlines.

## First cut

The first identity reel is kept unchanged next to the new one: `reel.svg`, `reel.mp4` (1920x1080, 30 fps)
and `poster.png` in this folder. It has 10 scenes in 26.5 seconds: wordmark, lockups, hooks, CLI,
activity band, redaction, record latency, replay, spec sheet and lockup. Its figures come from the
same sources as v2 (see below).
