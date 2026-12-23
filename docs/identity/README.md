# Identity reel

`reel.svg` is the motion identity of what-ive-done: 10 scenes in 26.5 seconds, looping. It is
drawn in code (SVG and CSS, no video, no script), so GitHub plays it inline. `reel.mp4` is the
same reel at 1920x1080 and 30 fps for sharing, and `poster.png` is its closing frame. With
reduced motion turned on, the SVG shows the closing frame as a still.

Scenes:
1. Wordmark: `wid` types on.
2. Lockups: the mark on paper and on ink.
3. Hooks: the 15 default hook events fire around the mark.
4. CLI: `wid init --local`, `wid sessions`, `wid stats`, `wid serve`.
5. Activity band: one cell per tool call of the synthetic session, failures outlined, with its
   summary line.
6. Redaction: a token in a hook payload is stored as `[REDACTED:github-token]`.
7. Record latency: 4.8 ms median, 5.5 ms p95.
8. Replay: two-line transcript rows lit by the playhead, a denied command in red.
9. Spec sheet: the stack.
10. Lockup.

Every figure in the reel comes from this repository: the hook list from `src/init.rs`, the
session summary from `web/src/summary.test.ts` (the synthetic session in
`scripts/synth_session.py`, which also provides the replayed calls and their result lines), the
latency from the README's Performance section, and the stack from
`Cargo.toml` and the README. The band's cell colors and heights are drawn to match the summary
(105 calls, 7 failed, mostly Bash), not read from a recording.

Type is Geist Mono (SIL Open Font License 1.1), converted to outlines.
