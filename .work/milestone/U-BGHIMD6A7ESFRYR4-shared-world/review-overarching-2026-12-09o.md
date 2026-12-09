# Overarching review 20 (2026-12-09)

Range dab24ae6..de54ae44: review 19's fixes, task/count-least, task/measure-gate, task/prune-proof.
Reviewer: openai-codex/gpt-6.2-astra through pi (read-only); each finding checked by a Fable verify
against main and the branches in flight. All five hold in substance (four confirmed, one in part);
none was already recorded, and no branch in flight fixes one. Review 19's fixes hold.

## Findings, by severity after the verify

1. **Deploy can succeed with part of its evidence lost.** deploy.sh's fetch pipes the remote tar
   into a local one with `|| true`, so a cut stream can lose the shots, the provenance or later
   files of run/ while the deploy exits 0, against its own header. **The code is wrong** →
   B-R4W7IBJCD3XA3DDJ (p2).
2. **A startup failure inside a stamped run skips the gate.** env.sh's server_start and
   player_join exit 1 once the stamp has begun (bench, frames and its sync-word check, ui-screen,
   the shot), so a startup timeout on a host that became busy is a plain failure, never void,
   against D-I3IQ65MTM54VNXKW's verdict-first rule. Low weight: no number is published. **The code
   is wrong** → B-QCG4VN2KZZ4TX5TD (p3), after task/harness-step1, which keeps these helpers in
   shell.
3. **The actor loaders count their own way.** rig.rs (frames), doll.rs and rigs.rs (bones, worded
   two ways) check counts by hand where content uses between, within and at_least; count-least's
   scope was core/src/content only, and D-P47MGYQK4IQPVQZO is silent on loaders' numbers. **The
   code is wrong**, under one way per thing → B-M7PGMWDHOTERB7YD (p3), which also amends D-P47M.
4. **D-KMHX and prune-builds' header misstated the listing.** A live folder is not listed, a dead
   folder in use is listed as in use (no size), and under --remove a folder judged again may be
   kept as come back or unknown; the record said "anything else is listed as unknown", the header
   "never listed" for a folder in use. **The prose is wrong** → fixed in both, in the Fable
   verify's wording rather than pi's.
5. **B-OVJL named a path that does not exist** (core/src/assets/validate.rs). **The record is
   wrong** → fixed to core/src/content/assets/validate.rs; its Notes filled, priority 3.

## For the owner

Nothing new.
