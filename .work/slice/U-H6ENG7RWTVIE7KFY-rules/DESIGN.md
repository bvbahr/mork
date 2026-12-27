# Design: rules

Rules in content: a strict part of CEL, typed at load, run without heap. Nothing here is built. How to read the marks:
- `path#symbol`: read in the checkout; its code was the same from f327186b5 to 27c6de604.
- [spec]: CEL's language definition, <https://github.com/cel-expr/cel-spec/blob/master/doc/langdef.md> at commit
  18643d30 (2026-12-18), latest release v0.27.0. `google/cel-spec` now leads there.
- [probe]: a throwaway project run for this design on a loaded build host, and not kept. It read rules with `cel-core`'s
  parser and ran them in the flat form of section 4. Its times are an order of magnitude and no more.
- (supposed): not checked.

## 1. Decisions

1. **Our own small implementation**, in `core/src/rules/`, about 700 lines without tests (supposed). No crate checks
   types, runs without heap and agrees with the reference at the edges.
2. **The strict part refuses more than CEL and never answers otherwise.** What it takes gives CEL's answer.
3. **A rule becomes a flat list of steps** at load. Names become places in an array of facts. A failure is a value on
   the stack, so `&&` and `||` treat it as CEL does.
4. **An envelope is one Rust struct**, made by one macro. Its fields are the names a rule may read.
5. **The first event is a noise in earshot of an idle mob**: a rule on the kind's `hearing` says whether it wakes.
6. **cel-go is the reference**, run by hand. Its answers are kept in a file that a test holds to the content's rules.
7. **1,000 rules may take 0.4 ms of a tick**, a twentieth of its 8 ms.

## 2. The language

### What is in, and what it means

| Part | Meaning | Source |
| --- | --- | --- |
| `int` | 64 bits, signed. A result out of range is an error | [spec] Values, Overflow |
| `double` | 64-bit IEEE 754. `1.0 / 0.0` is infinity, not an error | [spec] Equality; infinity: [probe] |
| `bool`, `string` | A string is a sequence of code points | [spec] Values |
| `+ - *`, unary `-` | Two ints or two doubles, never mixed | [spec] "no automatic arithmetic conversions" |
| `/` | Ints round toward zero: `-7 / 2` is `-3`. By zero: error | [probe]; the spec doesn't say |
| `%` | Ints alone. Takes the left side's sign: `-7 % 2` is `-1`. By zero: error | sign: [probe] |
| least int `/ -1`, `% -1`, negated | Error (overflow), all three | [probe], cel-go |
| `== !=` | Two of one type. NaN equals nothing, itself included | [spec] Equality |
| `< <= > >=` | Two of one type. With a NaN always false. `false < true` | [spec] Ordering |
| string order | By UTF-8 bytes, which is the order of code points. Rust's `str` does the same | [spec] Ordering |
| `!` | Turns a bool round. An error stays an error | [spec] Logical Operators |
| `&&`, `\|\|` | If either side decides, that is the answer, even when the other side fails | [spec] Logical Operators |
| `c ? a : b` | Runs one branch. `a` and `b` have one type. If `c` fails, all fails | [spec] Logical Operators |
| names | `a.b.c`, looked up whole in the envelope | [spec] Name Resolution |

- Precedence and grouping are the spec's table. `a ? b ? 1 : 2 : 3` without brackets is no CEL, so it is refused.
- The spec contradicts itself on NaN: "Numeric Values" says two NaNs are equal, "Equality" says they are not. All three
  implementations I ran follow "Equality", and so do we.
- **Mixed comparison is refused.** At run time CEL compares `1 < 2.0` on one number line, but its type checker demands
  one type on both sides ([spec] Comparison Operators). We always check, so we take the checker's rule, as cel-go does.
- **A minus right before a number is part of the number,** as in the spec's grammar. So the least int can be written,
  and `-(9223372036854775808)` is refused, as that number alone is too large.
- With no dynamic values every rule can be typed before it runs ([spec] Gradual Type Checking). So
  `no_matching_overload` cannot happen at run time. Division by zero and overflow are the only failures.

### Where it says less than CEL

Refused at load by name and place:
- calls, macros, lists, maps, `in`, indexing, messages
- `null`, bytes, `uint` (`1u`), hex ints, raw and triple-quoted strings
- `+` on strings, as it needs heap
- a leading dot (`.a.b`), and reserved words anywhere in a name, where CEL allows some as fields
- escapes other than `\\`, `\'` and `\"`; other characters are written as themselves
- comments, which belong in the TypeScript beside the rule
- two unary signs in a row, `--a` and `!!a`; `a - -5` is taken, as its second minus is the number's. cel-go drops such
  pairs before it runs anything, so `--(-9223372036854775808)` is the least int there and an overflow for whoever
  negates twice. `-(-a)` is taken, and negates twice in both
- a text as a branch of `? :`. No envelope gives a text yet, and the check of words below stays a check of two sides
- a double too large for 64 bits (`1e400`), which cel-go refuses too
- **a word that can't occur**: when the envelope says a text is one of `step`, `land`, `build`, then
  `noise.what == 'biuld'` is refused, and so is `'biuld' == noise.what`. The same for `!=`. CEL would answer `false` for
  ever. This goes past CEL's own checker. Since no choice gives a text, a written word always stands right beside the
  name it is compared with. `<` and its like take any word, as an order has a place for each.

None of these changes an answer. Each can be taken in later without touching a rule already written.

### The limits, in code

| Limit | Value | Why |
| --- | --- | --- |
| length of a rule | 2,048 bytes | far past a rule somebody can read |
| steps | 256 | the spec asks for 32 terms of `\|\|`; with a comparison in each that is 158 steps |
| stack | 32 values | 768 bytes on the sim thread's stack [probe] |
| nesting (brackets, unary signs, branches) | 32 | the spec asks for 24 choices in a row and 12 nested levels |
| names in an envelope | 64 | one byte is the place, and there is room to spare |

A rule past one is refused by the limit's name. The number of rules needs none of its own: each belongs to a content
entry, and the payload of shared content holds at most 256 KiB (`core/src/content/shared.rs#MAX_SHARED_CONTENT_BYTES`).

## 3. A crate, or our own

Looked up on crates.io on 2026-12-26. `unsafe` is a count of lines with the word in the published source.

| Crate | Date, licence | Types at load | Heap per run | Pulls in | `unsafe` |
| --- | --- | --- | --- | --- | --- |
| `cel` 0.16.1 | 2026-11-24, MIT | no: `1 + 'a'` compiles [probe] | 31 allocations [probe] | 31 crates | 127 |
| `cel-core` 0.5.1 | 2026-02-16, MIT/Apache-2.0 | yes, but too lax [probe] | 3 allocations [probe] | 27 crates | 0 |
| `cellang` 0.7.0 | 2026-08-10, MIT | yes, says its README | not run | miette, rowan, regex, time | 0 |
| `rscel` 1.0.9 | 2026-11-15, MIT | not looked into | not run | protobuf, chrono, uom | 0 |
| `cel-cxx` 0.2.5 | 2026-07-01, Apache-2.0 | cel-cpp's | not run | Google's C++, by `cxx` | 9 |
| `cel-emit` 0.9.0 | 2026-11-18, MPL-2.0 | cel-core's (supposed) | not run | cel-core | 0 |
| `ferricel-core` 0.16.0 | 2026-12-21, Apache-2.0 | not looked into | not run | `cel`, wasmtime | 0 |

- `cel` was `cel-interpreter` until July 2025. All its `unsafe` is in its generated ANTLR parser.
- `cel-cxx` needs a C++ build. `cel-emit` writes Rust at build time, but content loads at run time. `ferricel-core`
  compiles to WebAssembly and brings an engine for it. So these three are out by their kind.
- `cellang` and `rscel` pull in as much as `cel-core` or more, for a tree and values on the heap (supposed, not run).

**Why not `cel-core` for load and our own steps for running?** That is what the probe does, and it works: 60 lines turn
its tree into steps. Three things speak against it:
- Its checker takes `1 < 2.0`, `1 == 1.0`, `true ? 1 : 2.0`, `1e400` and an unbracketed `a ? b ? 1 : 2 : 3` [probe].
  cel-go refuses all five. We would check every tree again, so its checker saves nothing.
- The core is linked into the client too. 27 crates come along for a language of fifteen operators.
- It has had no release since February.

**What our own costs.** Lexer 150 lines, parser with types 300, running 120, envelopes 130 (supposed; the probe's
unpolished steps and runner are 50). One pass does it: a recursive-descent parser knows each part's type as it returns
and writes the steps as it goes, so there is no tree. The risk is a subtle wrong answer; section 8 is there for that.

## 4. The flat form

```rust
enum Step {                                  // 16 bytes [probe]
    Push(Constant),                          // bool, i64, f64, or the number of one of the rule's texts
    Read(u8),                                // a fact, by its place in the envelope
    Not, Negate,
    Two(Operator),                           // + - * / % == != < <= > >=
    SkipIf { decides: bool, to: u16 },       // after the left side of && (false) or || (true)
    Join { decides: bool },                  // after the right side
    Branch { otherwise: u16, end: u16 },     // after the condition of ? :
    Jump(u16),
}
enum Value<'a> { Bool(bool), Int(i64), Double(f64), Text(&'a str), Failed(Failure) }   // Copy
```

- **Failure** is a value: `DivisionByZero` or `Overflow`. Arithmetic, comparison, `!` and `-` hand it on.
- **`&&` and `||`**: `SkipIf` leaves when the left side decides. If the left side failed, the right side still runs, and
  `Join` lets it decide. If neither decides and one failed, the result is the failure.
- **`? :`**: a failed condition jumps to `end` and stays on the stack as the result.
- **Order**: the spec leaves open which of two failures comes out. We keep the left one and only count it.
- **Names** are resolved at load to a place. No text is looked up as a rule runs.
- **All rules of a server lie in one `Rules`:** one array of steps, one of texts, and for each rule its place in both. A
  table such as `HearingTable` holds only a rule's number, `RuleId<Waking>`, which is `Copy`. So `ServerOptions` stays
  `Copy`, as `Shared::new` needs it, and nothing in it hides heap.
- **Ids and rules can't be mixed up.** Both come from one content: `Rules` and each table that holds ids carry the
  digest of that content's rule texts. The server's start refuses a table whose digest isn't its `Rules`', in tests too,
  where `sim.rs#customize_kinds` and `sim/passive.rs` build tables from changed kinds. They hand over the rules of the
  same kinds. After the start neither changes, so nothing is checked as a rule runs.
- **Memory** is taken once, at the start. `Shared::new` gets `&Rules` beside the payload and the mobs of a new world,
  and copies its arrays into the block, as it copies the payload. So `Shared::bytes` and `server.rs#block_bytes` count
  them, and the tests that weigh what `Block::allocate` adds see them too (D-PSG42SGCEEZ762OS). The loader's own copy
  goes when the server has started. At most 4 KiB of steps for one rule, about 1 KiB for one of a dozen names.
- **Facts lend their texts,** so a value borrows and nothing is copied.
- **The checks at load carry the run**: types, targets inside the list, the deepest stack. The runner still indexes
  safely, without `unsafe`, which the workspace denies (`Cargo.toml`).
- Every jump goes forward, so a rule ends after at most as many steps as it has.

[probe]: a runner of this form gave the same answer as cel-go v0.33.5 on 100,000 drawn rules, 15,121 of them failures.
It made no allocation.

## 5. Envelopes

```rust
rule_envelope! {
    /// Whether a noise in its earshot wakes a mob that hunts nobody.
    pub struct Waking gives bool, or false when it fails {
        /// What made it.
        what: "noise.what" => one of NoiseKind,
        /// How far off it was made, in metres.
        distance_m: "noise.distance_m" => double,
        /// How far it carries, in metres, before the hearer's own scale.
        radius_m: "noise.radius_m" => double,
        /// The sky's light, 0 to 15.
        sky: "sky.level" => int,
    }
}
```

- The macro makes the struct `Waking { what: NoiseKind, distance_m: f64, radius_m: f64, sky: i64 }`, its table of names
  and types, and the function that lays its fields into the array of facts. All three come from one line each, so
  **name, type and place can't drift**.
- The server asks by filling the struct: `rules.ask(id, &Waking { … })`. A missing field doesn't compile. What the
  compiler can't see is a right-typed but wrong value, such as the radius put in as the distance. The table's cases
  can't see it either, so the event's own test turns on each fact once (section 8).
- `NoiseKind` is a Rust enum with one word per variant. Its words are the closed set the checker knows.
- `RuleId<Waking>` is a type of its own, so a rule can't be asked with another envelope's facts.
- **A new envelope** is one such block, a content field of type `RuleText<ThatEnvelope>`, and one call of `ask`.
- **A mod author sees** the names, types and doc lines in the envelope's source. A refusal lists the readable names too.
  A page made from the tables is worth having once there are several envelopes, not now.

**When a rule fails** the envelope's stated answer stands: here `false`, the mob stays as it was. `ask` gives an
`Answer { value, failure }` marked `must_use`, and the only way to its value takes the counter.
- `ServerStats` counts failures by envelope and keeps the last kind at fault, as atomics like its others
  (`server/src/stats.rs`). The printed statistics gain a line:
  `rules: failed 3 (hearing.wakes 3, last mork.test:steerer)`.
- A rule that gives a double also fails when its answer is infinite or NaN. In CEL that is no error, so the envelope
  says it, not the language. The first envelope gives a bool; the rule for doubles is written with the first that needs
  it.

**Names that content declares**, needed from the next slices on and not built now:
- A person's `numbers` would be a family in an envelope, `person.numbers.*`, all ints. The checker gets the list of
  declared names as an argument. Each one read takes the next free place in the array of facts.
- Such a name must be a plain CEL word, so content that declares `in` or `two words` is refused where it declares it.
- Names of kinds and reasons are texts, not readable names: `job.kind == 'mork.test:carry'`. The declared keys are that
  text's closed set, so a misspelt key is refused.

## 6. In content

TypeScript, in a content pack, and the JSON it makes:

```ts
hearing: { range_scale: 1.0, wakes: "noise.what == 'build' || noise.distance_m < 4.0" },
```
```json
"hearing": { "range_scale": 1.0, "wakes": "noise.what == 'build' || noise.distance_m < 4.0" }
```

- **A plain string.** TypeScript could brand it or colour it, but can't check it without a second checker, and two would
  drift. One trap to document: `${4.0}` in a template writes `4`, an int. The load then refuses the comparison.
- **The core's load is the only judge.** `RuleText<E>` holds the text. `HearingContent::validate` calls its `compile`,
  and `ActorsContent#hearing_table` calls the same `compile` to put the rule into the server's `Rules`
  (L-J7RTJHSMA3CCETIP).
- Why not check it as serde reads it (`try_from`)? The error would name a line and column of the JSON and not the kind's
  key. `validate` is where keys are put in front (`core/src/content/actors/validate.rs`), and a later rule needs names
  from other files anyway.
- The build already runs that load over every set (`core/src/content/local.rs#validate_folder`), so a wrong rule fails
  the build with the same words as a server's start.

**Three refusals in full.** The place is the character, counted from 1:

```text
actors.json: actor kind mork.test:steerer: hearing.wakes: at 1, noise.loudness: no name this rule may read; it may
read noise.what, noise.distance_m, noise.radius_m, sky.level
actors.json: actor kind mork.test:steerer: hearing.wakes: at 18, <: compares a double with an int; write 4.0 for a
double
actors.json: actor kind mork.test:steerer: hearing.wakes: at 1, size(: a rule calls nothing
```

They are for `noise.loudness > 2.0`, `noise.distance_m < 4` and `size(noise.what) > 3`. Each is one line, wrapped here.

- **An overlay or mod replaces the whole string**, as it does any value (`content/lib/overlay.ts#change`). It can't
  patch half a rule. Whoever wants "the old rule, and also" repeats the old one. Two mods that change one rule conflict,
  which milestone/moddable's typed patches must refuse as for any field.
- **Tuning** (D-2SMYAVH65PNJUJ37): the text goes into `feed_tunable` as written. The kind's hearing stays structural, by
  its presence, as now. So a rule can change on an old world. A changed space changes the digest; that does no harm.
- **Clients get this rule**, since `actors.json` is shared. They check it in the one load and never run it. Rules in
  `server.json` never leave the server; the later envelopes belong there.
- `core/src/content/actors.rs` is a protocol source (`core/src/protocol.rs#PROTOCOL_SOURCES`), so the new field changes
  the protocol digest once. The files of `core/src/rules/` are not in that list. A client whose rules are older may
  refuse a server's text at the join, by file and place. It can't play by another meaning, as it runs none.

## 7. The first event: does a noise wake it?

Today a mob that hunts nobody and sees nobody takes the nearest noise in earshot and hunts who made it
(`server/src/sim.rs#sense`, `server/src/hearing.rs#nearest`). Every hearing kind wakes to everything in range.

With the rule: of the noises in earshot, it takes the nearest one **that its kind's rule says yes to**.
- Of real use: a kind that comes only for building, one that wakes only at night, one that ignores steps unless close.
  Today no value can say any of these; `range_scale` scales all noises alike.
- It uses all four types, and its answer changes the world: a mob walks to a player or doesn't.
- `range_scale` stays, and is judged first, so a rule is asked only about a noise in earshot.
- The rule must be asked for each such noise. Asked for the nearest alone, a step close by would hide a build farther
  off.
- A hunter that hears its own target (`heard_of`) asks nothing: the rule is about waking.
- The base set says `wakes: 'true'`, and so does every test kind but one. The field has no default (PILLARS.md: no
  silent fallback). With `true` the same noise is taken as today, so **nothing changes for the base set** but its
  digests.
- A player still makes one noise a tick, the loudest. By the base set's radii who builds while walking is heard to
  build, not to step.
- `loudest` gives only the radius now. It must also say which noise won; `Noise` gains `what`. A climber's step is a
  `step`. Of two equal radii today's `max_by` keeps the later in its list: build, then landing, then step.

The bound: 8 players and 128 idle hearers in one place ask 1,024 rules in one tick. So the 1,000 of the budget can
happen here.

**Turned down:**
- *How far a noise carries*, a rule in place of the four numbers of `NoiseContent`. Useful, but only for the players'
  kind and once per player and tick, and it would move four values that tests lean on. Its answer is a double, which
  needs the rule about infinity first.
- *When a hunter gives up* (`hunt.give_up_s`). Asked by every hunter each tick though the answer rarely changes, and a
  test must wait seconds of game time to see it.

## 8. Proof

**The reference is cel-go v0.33.5** (`cel.dev/cel-go`, 2026-12-16), Google's own, with a checker. The JavaScript ones
would run in the repo's Node, but are wrong at the very edges criterion 1 asks for [probe]:

| Rule | cel-go | `@bufbuild/cel` 0.6.2 | `@marcbachmann/cel-js` 8.0.1 |
| --- | --- | --- | --- |
| least int `% -1` | overflow | 0 | 0 |
| least int `/ -1` | overflow | overflow | 9223372036854775808 |
| `"\U0001F600" > "\uFFFD"` | true | false | false |
| `9223372036854775808` | refused | an int | an int |
| `1 < 2.0` | refused | true | true |

**Run by hand, with kept answers.** `tools/rules-reference/` holds a Go program of about 80 lines, with cel-go pinned in
`go.mod` and `go.sum`. It reads `core/tests/data/rule-cases.json` and writes the answers back into it: type and bits, or
failed, or refused. The suite never starts Go. Three things keep a kept answer true:
- The file holds a digest over its cases and answers and over every file of `tools/rules-reference/`, `go.mod` and
  `go.sum` among them. A test computes it again. So a case added, an answer edited, or a program or a version changed
  fails the suite until the program has run. This guards against slips, not against intent.
- **The table must hold every rule of the test content**, compared as text, for each envelope. A new or changed rule
  fails the test until its cases are made.
- A unit that changes `core/src/rules/` runs the program again, which must leave the file as it was.

**The cases**, about 150:
- a rule of its own for each row of the table in section 2, on constants and again on names, so that `Read` is covered
- ints at both ends of the range, for each operator; `/` and `%` with all four pairs of signs
- doubles: both zeros, NaN, infinity
- texts: empty, `"Z" < "a"`, outside ASCII, past U+FFFF
- `&&` and `||` with all nine pairs of true, false and failed; `? :` with a failure in each of its three parts
- precedence and grouping, a pair of operators each
- each rule of the test content, over every word of its texts and both sides of each number it compares with
- what we refuse. cel-go may take it, as we say less. The other way round fails the test: **we never take what cel-go
  refuses**

**Each case also says what we do with it:** taken, or refused for which reason. That is written by hand and not by the
program, since only this page decides it. So a checker that begins to refuse an operator fails, as one that takes too
much does. A NaN counts as a NaN, whatever its bits.

**500 drawn rules** are kept in the same way. They earn their place: they mix operators in ways nobody lists, and cost
milliseconds. The program can also draw 100,000 for whoever changes the language; that took cel-go 45 s [probe].

| Criterion | Test | Where |
| --- | --- | --- |
| 1 same answers | the table and the drawn rules | `core/src/rules/tests.rs`, no server |
| 2 the world goes another way | see below | `server/src/sim/hearing.rs`, one test in `server/tests/` |
| 3 refused at load | section 6's three messages, whole | `tools/content/tests/rules.rs`, in its one Node run |
| 3, every other refusal | by its reason and place; among them a rule that gives another type than its envelope, such as `sky.level` for `Waking` | `core/src/rules/tests.rs` |
| 4 no heap, failures counted | the steady scenario, and a kind whose rule fails | `server/tests/allocation.rs` |
| 5 the budget | `rules::bench` | `server/tests/world.rs`, section 9 |

**Criterion 2.** Two servers of the test set, whose compiled `actors.json` differs in one string on `mork.test:steerer`:
`noise.what == 'build'` and `noise.what != 'build'`. In both a player walks within earshot behind the mob, stops, and
builds. The first mob wakes at the build and not at the steps; the second wakes at the steps. Both wake, so neither run
passes because nothing happened. The content of a server is fixed at its start, so no shared scenario holds the pair;
that is its reason in `server/tests/servers.txt`. The pattern of patching a compiled folder exists
(`server/tests/allocation.rs#start_server_that_bashes`). The finer cases need no server: each of the four facts turning
the answer, and a farther noise that the rule takes while it turns down a nearer one.

**Criterion 4** extends the scenario that already wakes a `steerer` (`play_span`), with patched content and two spans:
- *Absorbed.* Only the steerer is in earshot. Its rule divides by zero on the left of an `||` and compares `noise.what`
  with a word on the right, so that a text is pushed. It wakes (`noises_heard` rises), and no failure is counted.
- *Failed.* Only a second hearing kind is in earshot, whose rule compares a word and then divides by zero. Failures are
  counted, and `noises_heard` doesn't rise.

Neither span allocates on the sim thread. How many failures are counted, one for each noise that was asked about, is
held exactly in `server/src/sim/hearing.rs`, where a tick has a known number of noises.

**Planted faults**, each of which must turn a test red before the slice closes:
- `&&` returns the failure of its left side at once; `||` likewise
- `*` grouped like `+`; `-` grouped from the right; the check of what a rule gives left out; `%` refused
- `/` rounds down; `%` takes the right side's sign; plain `+` in place of the checked one
- two places in an envelope swapped; the radius filled in as the distance
- the rule asked of the nearest noise alone; the stated answer turned round; a failure not counted
- the check of a closed word left out; `validate` without `compile`
- a heap copy of a text in `Push`; an absorbed failure counted; a table given to the server with another content's rules
- a line of the reference program changed without running it

**Cost to the suite** (supposed): the core's tests well under a second, the refusals no new Node start, the allocation
scenario a second mob, the server pair a few seconds. About 22 s of the 158 are free, says the milestone's PLAN.md.
`scripts/suite-times.sh` shows the truth at the merge.

## 9. The budget

**1,000 rules of 64 steps, each reading 13 names, take at most 0.4 ms of the sim thread's CPU at p99**, the filling of
the facts included.

- Why: a tick has 8 ms at p99 for everything (D-CBCY4M2MH23FPM7A), and hordes use much of it. Rules decide things and
  should stay a small line in it: a twentieth. The herd pass, the nearest thing there is, holds itself to 0.5 ms when
  active (`server/tests/world.rs#herd_unfold`).
- 0.4 ms is 400 ns a rule. If it is missed, the answer is fewer rules a tick, by a declared cap, not a larger share.
- The probe's runner took 0.12 to 0.19 ms for 1,000 rules of 56 steps on gpc21, without filling facts. I took the share
  from the tick, but I had seen that figure. So the budget is not a guess, and it is not tight.
- **The length has room.** 64 steps are three times the longest rule in the sketch the first game grows from, and 13
  names are more than any there reads. If a slice brings longer ones, the bench moves and not the budget.

**What runs:** the bench has an envelope of its own with 13 names, made by the macro, and a rule that reads each of them
once. `&&`, `||` and `? :` in it are set so that no side is skipped, but the branch that isn't taken. Its 64 steps are
those that *run*, counted by the bench once before it measures, and the facts are filled anew for every rule.

**How:** `rules::bench` beside the other benches of `server/tests/world.rs`, `#[ignore]`d and without a server: 1,000
separate rules, 2,000 rounds, thread CPU, p50, p99 and worst printed, no allocations asserted. Run by
`mise run deploy <unit> world --ignored --exact rules::bench`. No scenario asks 1,000 rules a tick, and `scenario-world`
would need a phase made for it, so a bench is the smallest run that answers.

`scenario-world` is still run once for the slice. The base content's `true` must not move `tick.cpu.p99`.

## 10. Steps

1. **Tracer: one rule from content to a changed world.** `core/src/rules/{mod,read,run}.rs` with names, constants,
   `== != < <= > >=`, `&&`, `||`, `!`; the envelope `Waking`; the field `wakes` (`core/src/content/actors.rs`,
   `actors/{validate,kinds}.rs`); `what` in `server/src/hearing.rs`; the ask in `server/src/sim.rs#sense`;
   `content/packs/mork.{test,bestiary}.ts`; `Rules` in the server's block and its count; the pair of servers. The tests
   that build a `HearingContent`, and those that write a kind's hearing as JSON (`core/src/content/actors/tests.rs`),
   name the rule.
2. **Failure:** arithmetic, `? :`, failures as values, the stated answer, the counter and its printed line
   (`core/src/rules/run.rs`, `server/src/stats.rs`), the allocation scenario.
3. **The reference:** `tools/rules-reference/`, the cases, the drawn rules, the test that holds the table to the
   content, a row in PILLARS.md's Agreements.
4. **Refusals:** the limits, the closed words, every message, the batch in `tools/content/tests/rules.rs`. The planted
   faults.
5. **The bench**, on the reference machine. Then the records: a decision for sections 2 to 5, and word to
   milestone/moddable that its criterion 2 is served.

The macro waits until step 2: with one envelope the tracer may write its table by hand, and the macro then replaces it.

**What later slices need, not built now and not shut out:**
- *Thousands of rules a day without a world.* `core/src/rules/` knows no server, no tick and no clock: facts in, answer
  out. At about 0.2 µs a rule [probe], 5,000 rules a day over thirty days take some 30 ms.
- *Names from content, and families of them* (section 5): the checker takes the declared names as one more argument.
- *Rules in `server.json`*: `RuleText<E>` is a plain content field and cares about no file.
- *Facts that are dear to gather.* All facts are filled before asking. If one costs a search, the load can tell which
  names a rule reads, and the caller fills only those. This and the names from content both need the filling to go by a
  list for each rule, where it now goes by the struct. The runner stays as it is.
- *What a person can't know.* An envelope holds only what they know, so a rule can't tell who did something when they
  only heard of it. Leaving it to the rules not to ask would not do (slice 5).
- *Weights and new values*: envelopes that give an int or a double, kept within bounds that content states.
- *Calls and lists*: refused by name today, so taking one in later changes no rule.

## 11. Settled with the milestone's lead

1. **The Go program sits in `tools/rules-reference/`.** It is the repo's first Go. It is run by hand, no build and no CI
   job needs it, and nothing in Node or Rust gives the right edges. Made outside the repo, nobody could repeat the
   answers. The owner allowed it on 2026-12-26, run by hand only.
2. **Rules read a person's `numbers` and don't set them.** A CEL rule changes nothing, it gives a value. An envelope can
   say which number its answer sets. The milestone's DESIGN.md says it so now.
