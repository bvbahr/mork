# Plan

Each task is a child unit of slice/avatar on a branch of its own, in DESIGN.md section 7's order; the why of each is in DESIGN.md.

## Steps
- [x] 0 datagram: the datagram ceiling from the transport (merged 2fc2d07)
- [x] 1 doll-load: U-M3P4GC6S3AP4HBLA delivered; manifest/rig/eye/clip loading and approved typed content integrated in 3acf095, CI 48126996103 green. Twist-last limits follow-up done by task/twist-order (U-OIVVKOGYSKKOVNUL; each joint reads and builds its turns in its own order, decision D-GNKQZ3VRTUWMPDFC); the startup gap closed with task/first-frame: content's load is its own launch marks, and the GPU's wake is in no budget (D-CBCY4M2MH23FPM7A); the per-file parse attribution is B-FWUTYJNYDQZABGEG.
- [x] 2 doll-mesh: delivered and closed (CI 48260931457, closed 36fdf0c3); the owner's eye on the grounded doll's height is asked apart (drive-calls/2026-12-09-doll-height). The assembler; the player kind's model `'skelly.body/player'`, `eye_height` 1.708 and the box
  height in `content/packs/mork.body.libsonnet`, the eye check at load. *Done when:* every assembled vertex lies in
  its bone's shipped `bind.box`; a set 2 cm off the doll's eye fails at load and the base set loads; crowd bench and first-frame time measured on the reference machine; a shot of the standing doll.
- [x] 3 locomotion: delivered and closed (merged b4b992f3, CI 48480478195); the owner accepted the interim gaits (locomotion sheet), feel judged in play at task 7. The derived motion (`actors::motion::Motion`) replaces the table's `Locomotion`; gaits, airborne hold, lower-body turn, reverse;
  remotes feed it. *Done when:* two replicas fed the same snapshot stream derive identical states per tick; a scenario
  takes a scripted player through idle, walk, run, jump; shots from a second client.
- [x] 4 pitch: delivered and closed (merged 3cb9992a, CI 48201832829). `pitch` in `MoveInput` and `ActorState`; the pitch layer. *Done when:* another client's doll bends to a
  scripted player's pitch; shots.
- [x] 5 action: merged f828c217 (CI 48484090323); the owner judges the strike (drive-calls/2026-12-10-action). The server's build state, the wire record, the protocol bump, the action layer. *Done when:* a second
  and a third client see break and place on the tick the edit lands, alike; 8-player bandwidth measured; shots.
- [x] 6 first-person: merged e23a2c42 (CI 48501788595); the owner judges five calls (drive-calls/2026-12-10-first-person). own row, nullable eye, horizontal anchor, bone collapse, own action at the click, the sweep test.
  *Done when:* the sweep passes; shots ahead, down at the legs, walking, digging, placing.
- [x] 7 measure: merged 1808afd9, closed as task/avatar-measure (U-PCDQYMJ3HGXCWKRQ); the owner accepted the shots and the frames' gaps, and left the feel to play later (drive-calls/2026-12-11-avatar). The frame scenario with 8 animated players on the reference machine (actors CPU and GPU, own-body fill, which takes in first-person's perf gap: the own row drawn whole in every run without an eye, one more doll in the pump and the draw, so frame baselines from before e23a2c42 are not like-for-like; eight builders striking in view, from task/action); perf line; the
  owner judges shots and feel.

## Verification
- Criterion 1 (drawn as the doll): task 2's shot and the bind-box test.
- Criterion 2 (states animated, the same on every client): tasks 3 and 5's replica and multi-client tests and shots.
- Criterion 3 (full body in first person, no clipping): task 6's sweep and shots.
- Criterion 4 (eight animated players in budget): task 7 on the reference machine.
- Criterion 5 (shots judged): the owner, at task 7.
